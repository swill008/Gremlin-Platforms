// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page's rules (D-05-CFG-PAGE, 05 S121-S131): one parent per input
//! the device's input module claims
//! (connected inputs only), the layout store (groups, order, names, held unsaved), the Type and
//! Output filters, the live decoration indexes, **Delete actions…** (one step, 05 S48) and the
//! announcements other views hear. The shared rows and the page's side of the profile's one Undo
//! list are [`ControlLayout`](super::control_layout::ControlLayout); this page is a
//! [`Page`](super::control_layout::Page) over a [`HardwareBackend`].
//!
//! No Qt. The device, its module file's claim and layout, the names and the profile come through
//! [`HardwareEnv`] and [`ProfileAccess`](super::control_layout::ProfileAccess).

use gremlin_core::event::InputType;
use gremlin_core::profile_model::{normalize_uuid, StepKind, StepPlace};
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::control_layout::{
    default_filtering, kind_word, parent_key, py_int, Event, Filter, InputKey, Item, Leaf, Page,
    PageError, ProfileAccess, ProfileEdits, Res, Row, RowChange,
};
use super::keyboard_layout::{squash, KeyLayout};
use super::logical_layout::{uuid_text, Claim};

pub const KINDS: [&str; 3] = ["axis", "button", "hat"];
pub const NO_DEST: [&str; 3] = ["all", "All devices", ""];
const ZERO_UUID: &str = "00000000-0000-0000-0000-000000000000";
/// Why the Device Bindings layout can't be changed while the page shows no device (the lead,
/// checkpoint C, D1 follow-up).
pub const NO_DEVICE_LAYOUT: &str = "Plug in a device to change its layout.";

/// The Type box's keys (`_TYPE_FILTERS`) and the action tag each picks.
pub const TYPE_FILTERS: [(&str, &str); 8] = [
    ("all", ""),
    ("vjoy", "map-to-vjoy"),
    ("keyboard", "map-to-keyboard"),
    ("mouse", "map-to-mouse"),
    ("xbox", "map-to-xbox"),
    ("macro", "macro"),
    ("mode", "change-mode"),
    ("other", ""),
];

/// `claim.type_of`: buttons when unknown.
pub fn kind_type(kind: &str) -> InputType {
    match kind {
        "axis" => InputType::JoystickAxis,
        "hat" => InputType::JoystickHat,
        _ => InputType::JoystickButton,
    }
}

/// `store.input_key`.
pub fn input_key(kind: &str, number: i64) -> String {
    format!("{kind}:{number}")
}

/// Rename's rule for a control's own name (S129): the text stripped; the system name, or
/// nothing, is no name of its own (""). The page's Rename and the Binding Flow Editor's (LG19)
/// both go by it.
pub fn own_name(text: &str, system_name: &str) -> String {
    let cleaned = pytext::strip(text);
    if cleaned == system_name {
        String::new()
    } else {
        cleaned.to_owned()
    }
}

/// What the page reads of a connected device (`dill.DeviceSummary`).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceInfo {
    /// `axis.axis_index` of each entry of `axis_map`, in order.
    pub axis_indices: Vec<i64>,
    pub axis_count: i64,
    pub button_count: i64,
    pub hat_count: i64,
}

/// `_device_index`: the input's place in the device's list (axes, buttons, hats); -1: none.
pub fn device_index(device: &DeviceInfo, kind: &str, hid: i64) -> i64 {
    if kind == "axis" {
        return device
            .axis_indices
            .iter()
            .position(|a| *a == hid)
            .map_or(-1, |i| i as i64);
    }
    if kind == "button" {
        if 1 <= hid && hid <= device.button_count {
            return device.axis_count + hid - 1;
        }
        return -1;
    }
    if 1 <= hid && hid <= device.hat_count {
        return device.axis_count + device.button_count + hid - 1;
    }
    -1
}

/// What the store reads from the program.
pub trait HardwareEnv {
    /// `hardware.device_info(guid)`; `None` where it raises (not connected).
    fn device_info(&self, guid: &str) -> Option<DeviceInfo>;
    /// `device.device_guid.uuid` when the device has one.
    fn device_uuid(&self, guid: &str) -> Option<String>;
    /// The module file's claim (`read_claim`); empty when the device has no file.
    fn claim(&self, guid: &str, device_name: &str) -> Claim;
    /// The device has a module file (the file [`Self::claim`] reads): it has a card on Home
    /// even while it is unplugged.
    fn has_module(&self, guid: &str, device_name: &str) -> bool;
    /// The device database's name for an input; `None` where there is none (or it raises).
    fn mapping_name(&self, device_guid: &str, kind: &str, hid: i64) -> Option<String>;
    /// `common.input_to_ui_string`.
    fn plain_name(&self, kind: &str, hid: i64) -> String;
    /// `store.layout_for` (the unsaved layout, else the file's), normalised.
    fn layout_for(&self, guid: &str, device_name: &str) -> KeyLayout;
    /// `store.pending_layout(guid)["names"]`; `None` when the device has no unsaved change.
    fn pending_names(&self, guid: &str) -> Option<Vec<(String, String)>>;
    /// `store.set_pending_layout(guid, layout, names, device_name)`.
    fn set_pending(
        &mut self,
        guid: &str,
        layout: &KeyLayout,
        names: &[(String, String)],
        device_name: &str,
    );
    /// The page's device uuid after each [`HardwareStore::load`]: the profile questions the
    /// page asks without a device (`device_bound_modes`, `device_inputs`) follow it
    /// (`_device_guid()`).
    fn follow_device(&self, _uuid: &str) {}
}

pub(crate) fn normalize(raw: &KeyLayout) -> KeyLayout {
    let mut groups: Vec<String> = Vec::new();
    for g in &raw.groups {
        let t = pytext::strip(g).to_owned();
        if !t.is_empty() && !groups.contains(&t) {
            groups.push(t);
        }
    }
    let mut order: Vec<String> = Vec::new();
    for k in &raw.order {
        let t = pytext::strip(k).to_owned();
        if !t.is_empty() && !order.contains(&t) {
            order.push(t);
        }
    }
    let mut group_of: Vec<(String, String)> = Vec::new();
    for (k, n) in &raw.group_of {
        let text = pytext::strip(n).to_owned();
        let key = pytext::strip(k).to_owned();
        if !key.is_empty() && groups.contains(&text) {
            match group_of.iter_mut().find(|(x, _)| *x == key) {
                Some(e) => e.1 = text,
                None => group_of.push((key, text)),
            }
        }
    }
    KeyLayout {
        groups,
        order,
        group_of,
    }
}

fn same_group(a: &str, b: &str) -> bool {
    pytext::casefold(&squash(a)) == pytext::casefold(&squash(b))
}

pub(crate) fn smap_set(map: &mut Vec<(String, String)>, key: &str, value: String) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(e) => e.1 = value,
        None => map.push((key.to_owned(), value)),
    }
}

pub(crate) fn smap_get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a String> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `HardwareLayoutStore`.
#[derive(Debug, Clone, Default)]
pub struct HardwareStore {
    pub guid: String,
    pub device_name: String,
    pub device: Option<DeviceInfo>,
    /// The shown device is a known card: a real id, plugged in or with a module file. While it
    /// is not (the null id the main window shows with no card), the layout can't be changed.
    pub known: bool,
    /// True while the store itself saves (a held change it made is not "changed elsewhere").
    pub writing: bool,
    /// `(kind, id)` to (device index, system name), claim order.
    inputs: Vec<((String, i64), (i64, String))>,
    groups: Vec<String>,
    order: Vec<String>,
    group_of: Vec<(String, String)>,
    names: Vec<(String, String)>,
}

impl HardwareStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_device(&mut self, env: &dyn HardwareEnv, guid: &str, device_name: &str) {
        self.guid = guid.to_owned();
        self.device_name = device_name.to_owned();
        self.load(env);
    }

    /// `load`: the claimed inputs, the layout and the names (unsaved ones first).
    pub fn load(&mut self, env: &dyn HardwareEnv) {
        self.device = None;
        if !self.guid.is_empty() && pytext::lower(&self.guid) != "unknown" {
            self.device = env.device_info(&self.guid);
        }
        let real_id = !self.guid.is_empty()
            && pytext::lower(&self.guid) != "unknown"
            && normalize_uuid(&self.guid) != ZERO_UUID;
        self.known =
            real_id && (self.device.is_some() || env.has_module(&self.guid, &self.device_name));
        let claim = if self.guid.is_empty() {
            Claim::default()
        } else {
            env.claim(&self.guid, &self.device_name)
        };
        self.inputs.clear();
        if let Some(device) = &self.device {
            for kind in KINDS {
                for hid in claim.ids_of(kind) {
                    let index = device_index(device, kind, hid);
                    if index < 0 {
                        continue;
                    }
                    let system = env
                        .mapping_name(&self.guid, kind, hid)
                        .unwrap_or_else(|| env.plain_name(kind, hid));
                    self.inputs.push(((kind.to_owned(), hid), (index, system)));
                }
            }
        }
        let layout = if self.guid.is_empty() {
            KeyLayout::default()
        } else {
            env.layout_for(&self.guid, &self.device_name)
        };
        let layout = normalize(&layout);
        self.groups = layout.groups;
        self.order = layout.order;
        self.group_of = layout.group_of;
        let held = if self.guid.is_empty() {
            None
        } else {
            env.pending_names(&self.guid)
        }
        .unwrap_or_default();
        self.names.clear();
        for ((kind, hid), _) in &self.inputs {
            let key = input_key(kind, *hid);
            let name = match smap_get(&held, &key) {
                Some(n) => n.clone(),
                None => claim.friendly_of(kind, *hid),
            };
            if !pytext::strip(&name).is_empty() {
                self.names.push((key, pytext::strip(&name).to_owned()));
            }
        }
        env.follow_device(&self.device_uuid(env));
    }

    /// `device_uuid`.
    pub fn device_uuid(&self, env: &dyn HardwareEnv) -> String {
        if self.device.is_some() {
            if let Some(nested) = env.device_uuid(&self.guid) {
                return nested;
            }
        }
        uuid_text(self.guid.trim_matches(|c| c == '{' || c == '}'))
            .unwrap_or_else(|| ZERO_UUID.to_owned())
    }

    fn layout_doc(&self) -> KeyLayout {
        normalize(&KeyLayout {
            groups: self.groups.clone(),
            order: self.order.clone(),
            group_of: self.group_of.clone(),
        })
    }

    fn all_names(&self) -> Vec<(String, String)> {
        self.inputs
            .iter()
            .map(|((kind, hid), _)| {
                let key = input_key(kind, *hid);
                let name = smap_get(&self.names, &key).cloned().unwrap_or_default();
                (key, name)
            })
            .collect()
    }

    fn save(&mut self, env: &mut dyn HardwareEnv) {
        if self.guid.is_empty() {
            return;
        }
        self.writing = true;
        env.set_pending(
            &self.guid,
            &self.layout_doc(),
            &self.all_names(),
            &self.device_name,
        );
        self.writing = false;
    }

    // --- Undo (a page step's before and after on the profile's one list).

    pub fn memento(&self) -> Value {
        let doc = self.layout_doc();
        json!({
            "guid": self.guid,
            "device_name": self.device_name,
            "layout": {
                "groups": doc.groups,
                "order": doc.order,
                "group_of": Value::Object(doc.group_of.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
            },
            "names": Value::Object(self.all_names().iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
        })
    }

    /// Puts the shown device's layout back from a memento (a refused step's layout part). A step
    /// undone on the one list comes back through the backend instead ([`held_of_memento`], B1).
    pub fn restore(&mut self, env: &mut dyn HardwareEnv, memo: &Value) {
        if memo["guid"].as_str() != Some(self.guid.as_str()) {
            return;
        }
        let layout = &memo["layout"];
        self.groups = strs(&layout["groups"]);
        self.order = strs(&layout["order"]);
        self.group_of = pairs(&layout["group_of"]);
        self.names = pairs(&memo["names"])
            .into_iter()
            .filter(|(_, n)| !n.is_empty())
            .collect();
        self.save(env);
    }

    // --- Reading.

    pub fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }

    fn split(key: &str) -> Option<(String, i64)> {
        let (kind, number) = match key.split_once(':') {
            Some((k, n)) => (k, n),
            None => (key, ""),
        };
        Some((kind.to_owned(), py_int(number)?))
    }

    fn item(&self, kind: &str, hid: i64) -> Option<Item> {
        let key = input_key(kind, hid);
        let (_, ((_, _), (index, system))) = self
            .inputs
            .iter()
            .enumerate()
            .find(|(_, ((k, h), _))| k == kind && *h == hid)
            .map(|(i, e)| (i, e.clone()))?;
        let group = smap_get(&self.group_of, &key).cloned().unwrap_or_default();
        let group = if self.groups.contains(&group) {
            group
        } else {
            String::new()
        };
        let second = smap_get(&self.names, &key).cloned().unwrap_or_default();
        let title = if second.is_empty() {
            system.clone()
        } else {
            second.clone()
        };
        Some(Item {
            kind: kind_type(kind),
            id: hid,
            identifier: key,
            group: if group.is_empty() { None } else { Some(group) },
            system_name: system.clone(),
            second_name: second,
            label: system,
            row_title: title.clone(),
            choice_label: title,
            hide_system: None,
            code: Some((index, false)),
        })
    }

    /// The input's index in the device's list.
    pub fn device_index_of(&self, identifier: &str) -> Option<i64> {
        let (kind, hid) = Self::split(identifier)?;
        self.inputs
            .iter()
            .find(|((k, h), _)| *k == kind && *h == hid)
            .map(|(_, (index, _))| *index)
    }

    fn keys(&self) -> Vec<String> {
        let known: Vec<String> = self
            .inputs
            .iter()
            .map(|((kind, hid), _)| input_key(kind, *hid))
            .collect();
        let mut out: Vec<String> = Vec::new();
        for k in &self.order {
            if known.contains(k) && !out.contains(k) {
                out.push(k.clone());
            }
        }
        let seen = out.clone();
        out.extend(known.into_iter().filter(|k| !seen.contains(k)));
        out
    }

    pub fn ordered(&self) -> Vec<Item> {
        self.keys()
            .iter()
            .filter_map(|k| {
                let (kind, hid) = Self::split(k)?;
                self.item(&kind, hid)
            })
            .collect()
    }

    pub fn exists(&self, identifier: &str) -> bool {
        self.get(identifier).is_some()
    }

    pub fn get(&self, identifier: &str) -> Option<Item> {
        let (kind, hid) = Self::split(identifier)?;
        self.item(&kind, hid)
    }

    pub fn key_for_index(&self, index: i64) -> String {
        self.inputs
            .iter()
            .find(|(_, (i, _))| *i == index)
            .map(|((kind, hid), _)| input_key(kind, *hid))
            .unwrap_or_default()
    }

    // --- Edits.

    fn ensure(&mut self, name: &str) -> String {
        let text = squash(name);
        if text.is_empty() {
            return text;
        }
        if let Some(existing) = self.groups.iter().find(|g| same_group(g, &text)) {
            return existing.clone();
        }
        self.groups.push(text.clone());
        text
    }

    pub fn ensure_group(&mut self, env: &mut dyn HardwareEnv, name: &str) {
        self.ensure(name);
        self.save(env);
    }

    pub fn rename_group(
        &mut self,
        env: &mut dyn HardwareEnv,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), String> {
        let old = pytext::strip(old_name).to_owned();
        let new = squash(new_name);
        if old.is_empty() || !self.groups.contains(&old) {
            return Err(format!("There's no group named '{old_name}'."));
        }
        if new.is_empty() {
            return Err("Give the group a name.".into());
        }
        if let Some(clash) = self
            .groups
            .iter()
            .find(|n| **n != old && same_group(n, &new))
        {
            return Err(format!(
                "There's already a group named '{clash}'. Choose another name."
            ));
        }
        for g in &mut self.groups {
            if *g == old {
                g.clone_from(&new);
            }
        }
        for (_, n) in &mut self.group_of {
            if *n == old {
                n.clone_from(&new);
            }
        }
        self.save(env);
        Ok(())
    }

    pub fn delete_group(&mut self, env: &mut dyn HardwareEnv, name: &str) {
        let text = pytext::strip(name).to_owned();
        self.groups.retain(|g| *g != text);
        self.group_of.retain(|(_, g)| *g != text);
        self.save(env);
    }

    pub fn place(
        &mut self,
        env: &mut dyn HardwareEnv,
        identifier: &str,
        group: Option<&str>,
        before: Option<&str>,
    ) {
        let key = identifier.to_owned();
        let folder = self.ensure(group.unwrap_or(""));
        if folder.is_empty() {
            self.group_of.retain(|(k, _)| *k != key);
        } else {
            smap_set(&mut self.group_of, &key, folder);
        }
        let mut order: Vec<String> = self.keys().into_iter().filter(|k| *k != key).collect();
        match before.and_then(|b| order.iter().position(|k| k == b)) {
            Some(at) => order.insert(at, key),
            None => order.push(key),
        }
        self.order = order;
        self.save(env);
    }

    pub fn move_group_before(
        &mut self,
        env: &mut dyn HardwareEnv,
        name: &str,
        before: Option<&str>,
    ) {
        let text = pytext::strip(name).to_owned();
        if !self.groups.contains(&text) {
            return;
        }
        self.groups.retain(|g| *g != text);
        match before
            .filter(|b| !b.is_empty())
            .and_then(|b| self.groups.iter().position(|g| g == b))
        {
            Some(at) => self.groups.insert(at, text),
            None => self.groups.push(text),
        }
        self.save(env);
    }

    pub fn sort_within(&mut self, env: &mut dyn HardwareEnv, how: &str) {
        let items = self.ordered();
        let mut order: Vec<String> = Vec::new();
        let mut folders = vec![String::new()];
        folders.extend(self.groups.clone());
        for folder in folders {
            let mut bucket: Vec<&Item> = items.iter().filter(|i| i.group_str() == folder).collect();
            let name = |i: &Item| {
                if how == "user" && !i.second_name.is_empty() {
                    i.second_name.clone()
                } else {
                    i.system_name.clone()
                }
            };
            bucket.sort_by(|a, b| {
                pytext::natural_key(&name(a))
                    .cmp(&pytext::natural_key(&name(b)))
                    .then(a.id.cmp(&b.id))
            });
            order.extend(bucket.iter().map(|i| i.identifier.clone()));
        }
        self.order = order;
        self.save(env);
    }

    pub fn sort_groups(&mut self, env: &mut dyn HardwareEnv) {
        self.groups.sort_by_cached_key(|g| pytext::natural_key(g));
        self.save(env);
    }

    /// Rename (S129): the module's friendly name; blank or the system name removes it.
    pub fn set_user_label(&mut self, env: &mut dyn HardwareEnv, identifier: &str, text: &str) {
        let Some(item) = self.get(identifier) else {
            return;
        };
        let cleaned = own_name(text, &item.system_name);
        if cleaned.is_empty() {
            self.names.retain(|(k, _)| k != identifier);
        } else {
            smap_set(&mut self.names, identifier, cleaned);
        }
        self.save(env);
    }
}

/// What a Device Bindings page step puts back into one device's held layout (B1).
#[derive(Debug, Clone, PartialEq)]
pub struct HeldWrite {
    /// The device as the store holds it (`HardwareStore::guid`).
    pub guid: String,
    pub device_name: String,
    pub layout: KeyLayout,
    /// Every claimed input's key ("button:3") with its name, "" when it has none.
    pub names: Vec<(String, String)>,
}

/// B1: a Device Bindings page step's memento as the device's held layout, for any device (the
/// shown one or not, the user's answer 8 a). The backend's once-registered restore writes it
/// (`set_pending_layout`) and sends the redraw notice. `None`: the memento names no device.
pub fn held_of_memento(memo: &Value) -> Option<HeldWrite> {
    let guid = memo["guid"].as_str().filter(|g| !g.is_empty())?;
    let layout = &memo["layout"];
    Some(HeldWrite {
        guid: guid.to_owned(),
        device_name: memo["device_name"].as_str().unwrap_or("").to_owned(),
        layout: KeyLayout {
            groups: strs(&layout["groups"]),
            order: strs(&layout["order"]),
            group_of: pairs(&layout["group_of"]),
        },
        names: pairs(&memo["names"]),
    })
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, n)| (k.clone(), n.as_str().unwrap_or("").to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

// --- The page.

/// What the page tells the outside besides the shared engine's [`Event`]s.
#[derive(Debug, Clone, PartialEq)]
pub enum HardwareEvent {
    /// `filtersChanged`.
    FiltersChanged,
    /// `deviceChanged`.
    DeviceChanged,
    /// `signal.inputItemChanged.emit(index)`; the model's own listener ignores it while
    /// [`HardwarePage::announcing`].
    InputItemChanged(i64),
}

/// What the Device Bindings page needs from the program.
pub trait HardwareBackend: ProfileAccess + HardwareEnv {
    fn event(&self, event: &Event);
    /// The engine's row hook ([`Page::rows_changed`]); the default sends the row event.
    fn rows_changed(&self, change: RowChange) {
        self.event(&change.event());
    }
    fn hardware_event(&self, event: &HardwareEvent);
    /// `binding_summary.item_note(real, indices)`.
    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String;
    /// The leaves of the input's binding number `index` (from 0, in its starts' order): what its
    /// start reaches.
    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf>;
    /// `type_filter_names()`: the Type box's entries.
    fn type_filter_names(&self) -> Vec<String>;
}

/// The page: the layout store, the Type and Output filters and the backend.
pub struct HardwarePage<B: HardwareBackend> {
    pub b: B,
    pub store: HardwareStore,
    action_type: String,
    dest_filter: String,
    dest_choices: Vec<String>,
    announcing: bool,
}

impl<B: HardwareBackend> HardwarePage<B> {
    pub fn new(b: B) -> Self {
        Self {
            b,
            store: HardwareStore::new(),
            action_type: "all".into(),
            dest_filter: "all".into(),
            dest_choices: vec!["All devices".into()],
            announcing: false,
        }
    }

    /// True while the page announces an input change itself; the model's listener for
    /// `inputItemChanged` does nothing then.
    pub fn announcing(&self) -> bool {
        self.announcing
    }
    pub fn action_type(&self) -> &str {
        &self.action_type
    }
    pub fn dest_choices(&self) -> &[String] {
        &self.dest_choices
    }

    fn gremlin(&self, message: &str) -> PageError {
        self.b.event(&Event::Log("error", message.to_owned()));
        PageError::Refused(gremlin_core::py_repr::str_repr(message))
    }

    fn action_filtering(&self) -> bool {
        !matches!(self.action_type.as_str(), "all" | "")
            || !NO_DEST.contains(&self.dest_filter.as_str())
    }

    /// `_leaf_ok`.
    fn leaf_ok(&self, tag: &str, dest: &str) -> bool {
        let kind = self.action_type.as_str();
        if !matches!(kind, "all" | "") {
            let named = TYPE_FILTERS
                .iter()
                .find(|(k, t)| *k == kind && !t.is_empty())
                .map(|(_, t)| *t);
            match named {
                Some(allowed) => {
                    if tag != allowed {
                        return false;
                    }
                }
                None => {
                    if kind == "other"
                        && TYPE_FILTERS.iter().any(|(_, t)| !t.is_empty() && *t == tag)
                    {
                        return false;
                    }
                }
            }
        }
        NO_DEST.contains(&self.dest_filter.as_str()) || dest == self.dest_filter
    }

    /// `_shown`: the numbers of the input's bindings (from 0) the Type and Output filters let
    /// through.
    fn shown(&self, real: Option<&InputKey>) -> Vec<usize> {
        let Some(real) = real else {
            return Vec::new();
        };
        let listed = 0..self.b.start_count(real);
        if !self.action_filtering() {
            return listed.collect();
        }
        listed
            .filter(|index| {
                self.b
                    .sequence_leaves(real, *index)
                    .iter()
                    .any(|(tag, _, dest)| self.leaf_ok(tag, dest))
            })
            .collect()
    }
}

impl<B: HardwareBackend> ProfileAccess for HardwarePage<B> {
    forward_profile!(b);
}

impl<B: HardwareBackend> Page for HardwarePage<B> {
    fn rows_changed(&self, change: RowChange) {
        self.b.rows_changed(change);
    }
    fn event(&self, event: &Event) {
        self.b.event(event);
    }
    fn step_place(&self) -> StepPlace {
        StepPlace::DeviceBindings
    }
    /// A layout step belongs to the shown device (S1), named in the one id form
    /// (`normalize_uuid`), as `on_pending` forgets it.
    fn step_device(&self) -> Option<String> {
        Some(self.store.guid.as_str())
            .filter(|g| !g.is_empty())
            .map(normalize_uuid)
    }
    /// The device's held layout, as the backend put it back (B1).
    fn reload_saved(&mut self) -> Res<()> {
        self.store.load(&self.b);
        Ok(())
    }
    /// No known device is shown: no layout step, from the rows' menus or the control API.
    fn layout_refusal(&self) -> Option<String> {
        (!self.store.known).then(|| NO_DEVICE_LAYOUT.to_owned())
    }
    fn device_guid(&self) -> String {
        self.store.device_uuid(&self.b)
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        input_key(kind_word(kind), id)
    }
    fn emit_store_changed(&mut self) {
        // The store's own listeners hear each held change.
    }
    fn memento(&self) -> Value {
        self.store.memento()
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.store.restore(&mut self.b, m);
        Ok(())
    }
    fn group_names(&self) -> Vec<String> {
        self.store.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.store.ordered()
    }
    fn exists(&self, identifier: &str) -> bool {
        self.store.exists(identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.store.get(identifier)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.store.ensure_group(&mut self.b, name);
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        match self.store.rename_group(&mut self.b, old, new) {
            Ok(()) => Ok(()),
            Err(message) => Err(self.gremlin(&message)),
        }
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.store.delete_group(&mut self.b, name);
        Ok(())
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.store.place(&mut self.b, identifier, group, before);
        Ok(())
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.store.move_group_before(&mut self.b, name, before);
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.store.sort_within(&mut self.b, how);
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.store.sort_groups(&mut self.b);
        Ok(())
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.store.set_user_label(&mut self.b, identifier, text);
        Ok(())
    }
    fn delete(&mut self, _identifier: &str) -> Res<()> {
        // Claimed inputs aren't removed here (Module Setup owns them).
        Ok(())
    }
    fn set_hide_system(&mut self, _identifier: &str, _hide: bool) {}

    fn type_order(&self) -> Vec<InputType> {
        vec![
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
        ]
    }
    fn can_remove(&self, _item: &Item, _mode: &str) -> bool {
        false
    }
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        vec![
            ("liveIndex".into(), json!(-1)),
            ("deviceIndex".into(), json!(-1)),
            ("kind".into(), json!("")),
            ("hwId".into(), json!(0)),
            ("note".into(), json!("")),
        ]
    }
    fn parent_subtitle(&self, item: &Item, _extra: &[Row], mode: &str) -> String {
        let real = self.real_item(item, mode);
        self.b.item_note(real.as_ref(), None)
    }
    fn parent_fields(&mut self, item: &Item, _extra: &[Row], mode: &str) -> Vec<(String, Value)> {
        let real = self.real_item(item, mode);
        let indices = self.shown(real.as_ref());
        let index = item.code.map_or(-1, |c| c.0);
        vec![
            ("liveIndex".into(), json!(index)),
            ("deviceIndex".into(), json!(index)),
            ("kind".into(), json!(kind_word(item.kind))),
            ("hwId".into(), json!(item.id)),
            (
                "note".into(),
                json!(self.b.item_note(real.as_ref(), Some(&indices))),
            ),
        ]
    }
    fn filtering(&self, filter: &Filter) -> bool {
        self.action_filtering() || default_filtering(filter)
    }
    fn visible_parent(
        &self,
        filter: &Filter,
        item: &Item,
        _extra_count: usize,
        binding_count: usize,
        mode: &str,
    ) -> bool {
        if filter.ungrouped_only && !item.group_str().is_empty() {
            return false;
        }
        if filter.no_actions && binding_count > 0 {
            return false;
        }
        if self.action_filtering() && self.shown(self.real_item(item, mode).as_ref()).is_empty() {
            return false;
        }
        self.matches(item, &filter.search, &filter.type_filter)
    }
    fn before_rebuild(&mut self, mode: &str, facts: Option<&dyn gremlin_core::usages::UsageFacts>) {
        let mut dests: Vec<String> = Vec::new();
        if self.b.has_profile() {
            let reals: Vec<Option<InputKey>> = self
                .store
                .ordered()
                .iter()
                .map(|item| self.real_item(item, mode))
                .collect();
            // Every row's leaves in one ask over the build's answers: one walk of the profile's
            // connections, not one per row, and no snapshot of the program of its own.
            for (_tag, _label, dest) in self.b.leaves_of(&reals, facts).into_iter().flatten() {
                if !dest.is_empty() && !dests.contains(&dest) {
                    dests.push(dest);
                }
            }
        }
        self.dest_choices = std::iter::once("All devices".to_owned())
            .chain(dests)
            .collect();
    }
    fn after_rebuild(&mut self) {
        self.b.hardware_event(&HardwareEvent::FiltersChanged);
    }
}

impl<B: HardwareBackend> super::control_layout::ControlLayout<HardwarePage<B>> {
    /// `setDevice`: shows another device; the one Undo list keeps its steps (05 S37, S127).
    pub fn set_device(&mut self, guid: &str, device_name: &str) {
        if guid == self.page.store.guid && device_name == self.page.store.device_name {
            return;
        }
        let page = &mut self.page;
        page.store.set_device(&page.b, guid, device_name);
        self.reset_selection();
        self.rebuild();
        self.page.b.hardware_event(&HardwareEvent::DeviceChanged);
    }

    /// `reload`.
    pub fn reload(&mut self) {
        let page = &mut self.page;
        page.store.load(&page.b);
        self.rebuild();
    }

    /// `_on_pending`: the module store held, discarded or replaced a change. A Discard or Replace
    /// forgets that device's page steps, whichever device is shown (06 S83, S1); the other
    /// devices' steps stay (8 a).
    pub fn on_pending(&mut self, what: &str, guid: &str) {
        if self.page.store.writing {
            return;
        }
        let forget = what == "discarded" || what == "replaced";
        if forget {
            let device = Some(guid).filter(|g| !g.is_empty()).map(normalize_uuid);
            self.page
                .forget_page_steps(StepPlace::DeviceBindings, device.as_deref());
            self.page.b.event(&Event::RevisionChanged);
        }
        let key = |g: &str| {
            g.trim()
                .trim_matches(|c| c == '{' || c == '}')
                .replace('-', "")
                .to_lowercase()
        };
        if !guid.is_empty() && key(guid) != key(&self.page.store.guid) {
            return;
        }
        let page = &mut self.page;
        page.store.load(&page.b);
        self.rebuild();
    }

    /// `_on_input_changed`.
    pub fn on_input_changed(&mut self) {
        if !self.page.announcing {
            self.on_external();
        }
    }

    /// `_on_devices_changed`.
    pub fn on_devices_changed(&mut self) {
        let guid = self.page.store.guid.clone();
        if guid.is_empty() {
            return;
        }
        if self.page.store.device.is_none() {
            self.reload();
            return;
        }
        // Plugged in or unplugged with a module (D-OFFLINE-EDIT): the owner of the controls
        // answers with another list (the stick's own, or the selected ones), so the rows' places
        // follow it. A device that is gone with no module keeps its rows until reload.
        let now = if pytext::lower(&guid) == "unknown" {
            None
        } else {
            self.page.b.device_info(&guid)
        };
        if now.is_some() && now != self.page.store.device {
            self.reload();
        }
    }

    /// `setActionFilters`: the Type and Output boxes (S124).
    pub fn set_action_filters(&mut self, type_key: &str, dest: &str) {
        self.page.action_type = if type_key.is_empty() {
            "all".into()
        } else {
            type_key.into()
        };
        self.page.dest_filter = if dest.is_empty() {
            "all".into()
        } else {
            dest.into()
        };
        self.rebuild();
    }

    /// `canDelete`: **Delete actions…** has something to delete: the control has a binding in
    /// the shown mode.
    pub fn can_delete(&self, key: &str) -> bool {
        matches!(self.spec(key), Some((_, Some(real))) if self.page.start_count(&real) > 0)
    }

    /// `deleteActions`: the control's whole binding in the shown mode, every start with the boxes
    /// only they reach, as one step (05 S48, S126).
    pub fn delete_actions(&mut self, parent: &str) -> Res<bool> {
        let Some((item, Some(real))) = self.spec(parent) else {
            return Ok(false);
        };
        if self.page.start_count(&real) == 0 {
            return Ok(false);
        }
        let label = format!("Delete actions of {}", item.choice_label);
        let done = self.apply_profile(
            &label,
            StepKind::Wiring,
            &mut |edits: &mut dyn ProfileEdits| edits.remove_starts(&real).map(|_| ()),
        )?;
        if done {
            self.announce_input(&item);
        }
        Ok(done)
    }

    /// Tells the other views this page changed the input's bindings (`inputItemChanged`); the
    /// model's own listener ignores it.
    fn announce_input(&mut self, item: &Item) {
        let Some(index) = self.page.store.device_index_of(&item.identifier) else {
            return;
        };
        self.page.announcing = true;
        self.page
            .b
            .hardware_event(&HardwareEvent::InputItemChanged(index));
        self.page.announcing = false;
    }

    /// `keyForDeviceIndex`.
    pub fn key_for_device_index(&self, index: i64) -> String {
        let key = self.page.store.key_for_index(index);
        let Some((kind, number)) = HardwareStore::split(&key).filter(|_| !key.is_empty()) else {
            return String::new();
        };
        parent_key(kind_type(&kind), number)
    }
}

#[cfg(test)]
mod tests;
