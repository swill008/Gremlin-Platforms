// SPDX-License-Identifier: GPL-3.0-only

//! The Search index (Python `gremlin/search_index.py`; 01 S157-S164, D-01-SEARCH-INDEX):
//! one row per action in every profile in the profiles folder, the open profile (its
//! unsaved changes, in place of its file's rows) and the Device Library's configurations.
//! Rows come from [`crate::usages`], so each action's references say what it uses;
//! nothing here lists action types or device kinds.
//!
//! Built on a program thread ([`crate::threads`]); [`SearchIndex::rows`] is an immutable
//! snapshot, readable while it builds. The plug-in point for more places to search is
//! [`SearchIndex::register_source`].
//!
//! Threads. Every change to the parts and the snapshot happens under one lock, and the
//! snapshot is swapped whole, so a reader sees either the old rows or the new ones. A
//! build bumps the generation; anything an older build or a source refresh finds is
//! dropped when the generation has moved on. Beyond Python (which runs these on the Qt
//! main thread or never overlaps them), two writes of the same part are ordered by when
//! they started reading: the open profile's rows carry a ticket taken while the profile is
//! held, and each file read a ticket taken before the file is read, so a slower, older
//! read never replaces a newer one (two saves of one file close together, a debounced
//! rebuild racing an explicit one). A problem found by a read that lost is dropped too,
//! and a file's or source's problem replaces its earlier one rather than listing it twice.

pub mod control_facts;
#[cfg(test)]
mod tests;
pub mod vjoy_feeds;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::clock::{Clock, SystemClock};
use crate::device_pack::wires_problem;
use crate::device_zip::{truthy, GMAP_JSON};
use crate::event::{InputType, UUID_KEYBOARD};
use crate::library::Library;
use crate::library_profiles::{DiskFiles, OpenProfile, OpenSlot, ProfileHistory, Profiles};
use crate::log::panic_text;
use crate::modules::{guid_key, UUID_OSC};
use crate::os_errors::{os_error_text, OsStyle};
use crate::plugins::bindings::Link;
use crate::profile_model::{normalize_uuid, LoadContext, ProfileModel};
use crate::profile_xml::Profile;
use crate::py_repr::str_repr;
use crate::pyjson::{self, utf8_error_text};
use crate::references::{self as refs, IdKey, Reference, Target};
use crate::search_query::{display, value_str, Labels, QueryRow, TargetKey};
use crate::stores::PACK_MAX_UNPACKED;
use crate::sync::{lock, Event};
use crate::threads::{self, Registry, ThreadHandle, TimerHandle};
use crate::usages::{iter_usages, Ref, Unlinked, Usage, UsageFacts};

/// The Bindings text's can't-send mark (`wiring.CANT_SEND`).
pub const CANT_SEND: &str = "\u{26a0}";
/// Progress notices while files are read, at most this often (`_NOTIFY_EVERY_S`).
pub const NOTIFY_EVERY: Duration = Duration::from_millis(250);
/// The open profile's rows are rebuilt this long after the last notice (`_follow_program`).
pub const FOLLOW_DELAY: Duration = Duration::from_millis(300);

/// The parts of a device folder file `_gmap_parts` reads (`device_library` constants).
const GMAP_MODULE: &str = "module.json";
const GMAP_WIRES: &str = "bindings/wires.json";
const GMAP_OUTPUTS: &str = "bindings/outputs/";

/// Roles that belong to the binding, not to one action (`_BINDING_ROLES`).
const BINDING_ROLES: [&str; 3] = ["reads-input", "runs-in-mode", "inherited"];

/// What the rows need of the program (the usages walk's facts), shareable with the
/// index's threads.
pub trait IndexFacts: UsageFacts + Send + Sync {}
impl<T: UsageFacts + Send + Sync> IndexFacts for T {}

/// One action of one binding, where it is and what it uses (`SearchRow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchRow {
    /// "profile" | "open" | "library"
    pub source: String,
    pub source_name: String,
    pub source_path: String,
    pub device_guid: String,
    pub device_name: String,
    pub mode: String,
    pub input_type: i64,
    pub input_id: IdKey,
    /// The system's name for the input.
    pub input_label: String,
    /// The user's name for the input.
    pub custom_name: String,
    pub action_tag: String,
    pub action_name: String,
    /// The binding's text.
    pub text: String,
    /// Display text of each target.
    pub targets: Vec<String>,
    pub target_keys: Vec<Target>,
    pub role: String,
    pub binding_index: usize,
    pub path: Vec<String>,
    /// Quick-filter kinds, sorted (Python's frozenset).
    pub kinds: Vec<String>,
    /// User-entered text of the action (`search_texts()`).
    pub notes: Vec<String>,
    /// The mode the binding is defined in, when this row is that binding seen from a child
    /// mode that inherits it ("" for the binding's own mode).
    pub inherited_from: String,
    /// What the action declared it uses; Health reads them.
    pub references: Vec<Reference>,
    /// The program or profile the action waits to have linked (05 S184); Health reads it.
    pub unlinked: Option<Unlinked>,
    /// The program command the binding is linked to: the binding root's `plugin-command`
    /// property (15 S10, S24). Neutral data: the index never reads a game's meaning. Not in
    /// [`SearchRow::to_value`] (Python has no such field).
    pub link: Option<Link>,
    /// The device's USB vendor and product id, when the program knew them as the rows were
    /// made (the device was plugged in); `None` otherwise. Not in `to_value`.
    pub vid_pid: Option<(u16, u16)>,
    /// When the place the row came from last changed (file modified time, milliseconds since
    /// 1970); `None` when it has no file or the time is unknown. Not in `to_value`.
    pub stamp_ms: Option<u64>,
    /// `target_keys` as the query reads them (JSON tuples).
    key_values: Vec<TargetKey>,
}

impl SearchRow {
    /// The row as JSON, field for field in Python's order (the golden files' form).
    pub fn to_value(&self) -> Value {
        json!({
            "source": self.source,
            "source_name": self.source_name,
            "source_path": self.source_path,
            "device_guid": self.device_guid,
            "device_name": self.device_name,
            "mode": self.mode,
            "input_type": self.input_type,
            "input_id": self.input_id.to_value(),
            "input_label": self.input_label,
            "custom_name": self.custom_name,
            "action_tag": self.action_tag,
            "action_name": self.action_name,
            "text": self.text,
            "targets": self.targets,
            "target_keys": self.key_values,
            "role": self.role,
            "binding_index": self.binding_index,
            "path": self.path,
            "kinds": self.kinds,
            "notes": self.notes,
            "inherited_from": self.inherited_from,
            "references": self.references.iter().map(|r| json!({
                "role": r.role,
                "target": r.target.to_value(),
                "text": r.text,
                "not_found": r.not_found,
                "where": r.where_,
                "why": r.why,
            })).collect::<Vec<_>>(),
        })
    }
}

impl QueryRow for SearchRow {
    fn field(&self, name: &str) -> &str {
        match name {
            "input_label" => &self.input_label,
            "custom_name" => &self.custom_name,
            "action_name" => &self.action_name,
            "action_tag" => &self.action_tag,
            "text" => &self.text,
            "mode" => &self.mode,
            "device_name" => &self.device_name,
            "source_name" => &self.source_name,
            _ => "",
        }
    }
    fn notes(&self) -> &[String] {
        &self.notes
    }
    fn targets(&self) -> &[String] {
        &self.targets
    }
    fn target_keys(&self) -> &[TargetKey] {
        &self.key_values
    }
    fn kinds(&self) -> &[String] {
        &self.kinds
    }
}

// ---- rows from a profile ------------------------------------------------------------

/// Quick-filter kind of a target (`TARGET_KINDS`; a new target kind adds its line here).
fn target_kind(target: &Target) -> Option<&'static str> {
    match target {
        Target::Vjoy(..) => Some("vjoy"),
        Target::Xbox(..) => Some("xbox"),
        Target::OscOut(..) => Some("osc"),
        Target::Mouse(..) => Some("mouse"),
        Target::Mode(..) => Some("mode"),
        _ => None,
    }
}

/// Quick-filter kind of a device (`DEVICE_KINDS` over `device_class.device_kind(guid)`:
/// only the built-in ids decide, with no name given).
fn device_kind(guid: &str) -> Option<&'static str> {
    let key = guid_key(guid);
    if key == guid_key(UUID_KEYBOARD) {
        Some("key")
    } else if key == guid_key(UUID_OSC) {
        Some("osc")
    } else {
        None
    }
}

/// `_kinds`.
fn kinds(device_guid: &str, custom: &str, keys: &[Target]) -> Vec<String> {
    let mut found: BTreeSet<&str> = BTreeSet::from(["action"]);
    if !custom.is_empty() {
        found.insert("name");
    }
    found.extend(device_kind(device_guid));
    for key in keys {
        if let Some(kind) = target_kind(key) {
            found.insert(kind);
        } else if let Target::Input(guid, ..) = key {
            found.extend(device_kind(guid));
        }
    }
    found.into_iter().map(str::to_owned).collect()
}

/// Bindings text without the can't-send mark (`_plain`): the index keeps plain facts;
/// only Health shows what can't be sent (01 S197).
fn plain(text: &str) -> String {
    text.replace(&format!("{CANT_SEND} "), "")
        .replace(CANT_SEND, "")
}

/// The program's names for controls and devices, as `search_query.display` reads them
/// (no holding profile: a device is named as the open profile stores it).
pub struct FactsLabels<'a>(pub &'a dyn UsageFacts);

/// [`FactsLabels`] for one profile's rows: a device is named as that profile stores it.
struct HeldLabels<'a> {
    facts: &'a dyn UsageFacts,
    held: &'a Profile,
}

/// A device's label by the one rule (`uuid.UUID(hex=guid_key)`); anything else is no device
/// id and the rule names it by its own text.
fn label_device(facts: &dyn UsageFacts, guid: &Value, held: Option<&Profile>) -> String {
    let key = guid.as_str().map(guid_key).unwrap_or_default();
    if key.len() == 32 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        refs::device_name(facts, &key, held)
    } else {
        value_str(guid)
    }
}

fn input_type_of(number: i64) -> Option<InputType> {
    Some(match number {
        1 => InputType::Keyboard,
        2 => InputType::JoystickAxis,
        3 => InputType::JoystickButton,
        4 => InputType::JoystickHat,
        5 => InputType::Mouse,
        6 => InputType::VirtualButton,
        _ => return None,
    })
}

fn id_of(value: &Value) -> Option<IdKey> {
    Some(match value {
        Value::Number(n) => match n.as_i64() {
            Some(n) => IdKey::Num(n),
            None => IdKey::Wide(n.as_u64()?.into()),
        },
        Value::Array(pair) => match pair.as_slice() {
            [scan, ext] => IdKey::Key(scan.as_i64()?, ext.as_bool()?),
            _ => return None,
        },
        Value::String(text) => IdKey::Text(text.clone()),
        _ => return None,
    })
}

impl Labels for FactsLabels<'_> {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        let kind = input_type_of(input_type)?;
        Some(refs::input_label(self.0, kind, &id_of(input_id)?))
    }

    fn device_name(&self, guid: &Value) -> String {
        label_device(self.0, guid, None)
    }
}

impl Labels for HeldLabels<'_> {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        FactsLabels(self.facts).input_label(input_type, input_id)
    }

    fn device_name(&self, guid: &Value) -> String {
        label_device(self.facts, guid, Some(self.held))
    }
}

type NameKey = (String, i64, IdKey, String);

fn name_key(guid: &str, input_type: i64, input_id: &IdKey, mode: &str) -> NameKey {
    (
        guid_key(guid),
        input_type,
        input_id.clone(),
        mode.to_owned(),
    )
}

/// `_custom_names`: the user's names for inputs, by device, type, id and mode.
fn custom_names(profile: &Profile) -> HashMap<NameKey, String> {
    let mut names = HashMap::new();
    for item in &profile.inputs {
        if item.action_name.is_empty() {
            continue;
        }
        let Ok(kind) = InputType::from_name(&item.input_type) else {
            continue;
        };
        let id = crate::usages::input_id_of(item);
        names.insert(
            name_key(&item.device_id, refs::type_number(kind), &id, &item.mode),
            item.action_name.clone(),
        );
    }
    names
}

/// The root property that links a binding to a program command (`plugin-command`, 15 S10).
const PLUGIN_COMMAND: &str = "plugin-command";

type LinkKey = (String, i64, IdKey, String, usize);

/// Each binding's plugin link, by device, input type, input id, mode and binding index: the
/// key a row has, so a row finds its binding's link without the walk knowing of links.
fn plugin_links(profile: &Profile) -> HashMap<LinkKey, Link> {
    let mut links = HashMap::new();
    for item in &profile.inputs {
        let Ok(kind) = InputType::from_name(&item.input_type) else {
            continue;
        };
        for (index, binding) in item.bindings.iter().enumerate() {
            let link = profile
                .action(&binding.root_action)
                .and_then(|root| crate::usages::actions::prop(root, PLUGIN_COMMAND))
                .and_then(|value| Link::from_property(value.trim()));
            if let Some(link) = link {
                links.insert(
                    (
                        guid_key(&item.device_id),
                        refs::type_number(kind),
                        crate::usages::input_id_of(item),
                        item.mode.clone(),
                        index,
                    ),
                    link,
                );
            }
        }
    }
    links
}

/// Every action of every binding in a profile as rows (`profile_rows`). The usages walk
/// yields, per binding, each action's declared uses followed by its uses-action, then the
/// binding's reads-input and one inherited use per child mode that runs it: those rows
/// again, seen in the child mode. `device_name`: one name for every row (a configuration's
/// device), "" for each input's own.
pub fn profile_rows(
    profile: &Profile,
    facts: &dyn UsageFacts,
    source: &str,
    source_name: &str,
    source_path: &str,
    device_name: &str,
) -> Vec<SearchRow> {
    let custom = custom_names(profile);
    let links = plugin_links(profile);
    let mut ids: HashMap<String, Option<(u16, u16)>> = HashMap::new();
    let labels = HeldLabels {
        facts,
        held: profile,
    };
    let mut rows: Vec<SearchRow> = Vec::new();
    let mut pending: Vec<Ref> = Vec::new();
    let mut binding: Vec<(Usage, Vec<Ref>)> = Vec::new();
    // Where the last binding's rows start and end (its inherited copies follow).
    let mut last = (0, 0);

    for item in iter_usages(profile, facts) {
        let role = item.usage.role;
        if role == "uses-action" {
            binding.push((item.usage, std::mem::take(&mut pending)));
        } else if role == "reads-input" {
            if let Some(first) = pending.first() {
                // The root's own uses, with no action of its own.
                let mut usage = item.usage.clone();
                usage.role = first.usage.role;
                binding.push((usage, std::mem::take(&mut pending)));
            }
            last.0 = rows.len();
            for (action, declared) in binding.drain(..) {
                let name = if device_name.is_empty() {
                    action.device_name.clone()
                } else {
                    device_name.to_owned()
                };
                let cname = custom
                    .get(&name_key(
                        &action.device_guid,
                        action.input_type,
                        &action.input_id,
                        &action.mode,
                    ))
                    .cloned()
                    .unwrap_or_default();
                let keys: Vec<Target> = declared.iter().map(|r| r.target.clone()).collect();
                let key_values: Vec<TargetKey> = keys
                    .iter()
                    .map(|k| match k.to_value() {
                        Value::Array(parts) => parts,
                        other => vec![other],
                    })
                    .collect();
                let role = declared
                    .first()
                    .map_or(action.role, |first| first.usage.role);
                let link = links
                    .get(&(
                        guid_key(&action.device_guid),
                        action.input_type,
                        action.input_id.clone(),
                        action.mode.clone(),
                        action.binding_index,
                    ))
                    .cloned();
                let vid_pid = *ids
                    .entry(guid_key(&action.device_guid))
                    .or_insert_with(|| facts.device_ids(&action.device_guid));
                rows.push(SearchRow {
                    link,
                    vid_pid,
                    stamp_ms: None,
                    source: source.to_owned(),
                    source_name: source_name.to_owned(),
                    source_path: source_path.to_owned(),
                    kinds: kinds(&action.device_guid, &cname, &keys),
                    device_guid: action.device_guid.clone(),
                    device_name: name,
                    mode: action.mode.clone(),
                    input_type: action.input_type,
                    input_id: action.input_id.clone(),
                    input_label: action.input_label.clone(),
                    custom_name: cname,
                    action_tag: action.action_tag.clone(),
                    action_name: action
                        .path
                        .last()
                        .cloned()
                        .unwrap_or_else(|| action.action_tag.clone()),
                    text: plain(&item.usage.text),
                    targets: key_values
                        .iter()
                        .map(|key| plain(&display(key, &labels)))
                        .collect(),
                    target_keys: keys,
                    key_values,
                    role: role.to_owned(),
                    binding_index: action.binding_index,
                    path: action.path.clone(),
                    notes: action.texts.clone(),
                    unlinked: action.unlinked.clone(),
                    inherited_from: String::new(),
                    references: declared
                        .iter()
                        .map(|r| Reference {
                            role: r.usage.role,
                            target: r.target.clone(),
                            text: r.usage.text.clone(),
                            not_found: r.usage.not_found,
                            where_: Vec::new(),
                            why: r.usage.why.clone(),
                        })
                        .collect(),
                });
            }
            last.1 = rows.len();
        } else if role == "inherited" {
            let Target::Mode(child) = &item.target else {
                continue;
            };
            for index in last.0..last.1 {
                let row = &rows[index];
                let cname = custom
                    .get(&name_key(
                        &row.device_guid,
                        row.input_type,
                        &row.input_id,
                        child,
                    ))
                    .cloned()
                    .unwrap_or_else(|| row.custom_name.clone());
                let mut copy = row.clone();
                copy.inherited_from = std::mem::replace(&mut copy.mode, child.clone());
                copy.kinds = kinds(&copy.device_guid, &cname, &copy.target_keys);
                copy.custom_name = cname;
                rows.push(copy);
            }
        } else if !BINDING_ROLES.contains(&role) {
            pending.push(item);
        }
    }
    rows
}

// ---- the Device Library's configurations ------------------------------------------------

/// Python `uuid.uuid5(uuid.NAMESPACE_URL, name)`.
fn uuid5_url(name: &str) -> String {
    const NAMESPACE_URL: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    let mut hasher = Sha1::new();
    hasher.update(NAMESPACE_URL);
    hasher.update(name.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    normalize_uuid(&hex::encode(bytes))
}

/// `_setup_uid`: a configuration's device id, or one made from its name.
pub fn setup_uid(guid: &str, name: &str) -> String {
    // `uuid.UUID(text)`: braces, "urn:" / "uuid:" and hyphens are dropped.
    let text = guid.trim().trim_matches(['{', '}']);
    let text = text.replace("urn:", "").replace("uuid:", "");
    let hex: String = text.trim_matches(['{', '}']).replace('-', "");
    if hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        normalize_uuid(&hex)
    } else {
        uuid5_url(&format!("gremlin-device:{name}"))
    }
}

/// `_setup_profile`: a configuration's wires as a profile that is never opened, filled
/// through the Library's own path (`add_inputs`, as a Device Pack import does).
pub fn setup_profile(wires: &Value, uid: &str) -> Result<ProfileModel, String> {
    let text = |block: &Value| match block {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let actions: Vec<String> = wires
        .get("actions")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_default();
    let inputs: Vec<String> = wires
        .get("modes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .flat_map(|mode| {
            mode.get("inputs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .map(text)
        .collect();
    let mut made = ProfileModel::new();
    made.add_inputs(uid, &inputs, &actions, false)
        .map_err(|e| e.to_string())?;
    Ok(made)
}

/// `device_library.setup_wires`: a configuration's wires (`{}` when it holds none), or why
/// they can't be read, in Python's words.
fn setup_wires(library: &Library, key: &str) -> Result<Value, String> {
    let bytes = match library.pack_read(key) {
        None => return Err("The configuration is gone.".to_owned()),
        Some(Err(strerror)) => {
            // `zipfile.ZipFile(path)` raised: `str(OSError)` names the file.
            let path = library.pack_path(key).unwrap_or_default();
            return Err(match fs::read(&path) {
                Err(e) => missing_pack_text(&e, &path),
                Ok(_) => format!("It couldn't be read ({strerror})."),
            });
        }
        Some(Ok(bytes)) => bytes,
    };
    pack_wires(&bytes)
}

/// `_read_pack`'s reason for a pack file that can't be opened.
fn missing_pack_text(e: &std::io::Error, path: &str) -> String {
    format!(
        "It couldn't be read ({}).",
        os_error_text(e, path, OsStyle::Errno)
    )
}

/// `device_library._read_pack(data)["wires"]` (`{}` when it holds none), or why the pack
/// can't be read, in Python's words and order: the zip, its size, gmap.json, the parts
/// `_gmap_parts` reads (module.json, wires.json, the outputs), then `testzip`.
pub fn pack_wires(data: &[u8]) -> Result<Value, String> {
    use std::io::Read;
    let cant = |why: &str| format!("It couldn't be read ({why}).");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
        .map_err(|_| cant("File is not a zip file"))?;
    if zip.len() > crate::stores::PACK_MAX_ENTRIES {
        return Err("This file has too many parts to read.".to_owned());
    }
    let mut names = Vec::with_capacity(zip.len());
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let file = zip.by_index_raw(i).map_err(|e| cant(&e.to_string()))?;
        total = total.saturating_add(file.size());
        let name = file.name().map_err(|e| cant(&e.to_string()))?;
        names.push(name.into_owned());
    }
    if total > PACK_MAX_UNPACKED {
        let mb = 1024 * 1024;
        return Err(format!(
            "This file is too big to read: it unpacks to {} MB and the most is {} MB.",
            total / mb,
            PACK_MAX_UNPACKED / mb
        ));
    }
    if !names.iter().any(|n| n == GMAP_JSON) {
        return Err("It has no gmap.json.".to_owned());
    }
    // `zf.read(name)`: the last member of that name, its CRC checked.
    let mut read = |index: usize, name: &str| -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut file = zip
            .by_index(index)
            .map_err(|_| cant(&format!("Bad CRC-32 for file {}", str_repr(name))))?;
        // A member may be bigger than its header says: read no more than the limit.
        let read = (&mut file)
            .take(PACK_MAX_UNPACKED + 1)
            .read_to_end(&mut bytes);
        if bytes.len() as u64 > PACK_MAX_UNPACKED {
            return Err("This file is too big to read.".to_owned());
        }
        read.map_err(|e| {
            // A stream cut short inside its declared sizes reads to a bad CRC in Python.
            if e.kind() == std::io::ErrorKind::UnexpectedEof
                || e.to_string().contains("Invalid checksum")
            {
                cant(&format!("Bad CRC-32 for file {}", str_repr(name)))
            } else {
                // Python's zlib.error out of the deflate stream: a damaged member.
                "It is damaged.".to_owned()
            }
        })?;
        Ok(bytes)
    };
    let mut json_part = |name: &str| -> Result<Value, String> {
        let index = names.iter().rposition(|n| n == name).unwrap_or_default();
        let bytes = read(index, name)?;
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(_) => {
                let why = utf8_error_text(&bytes).unwrap_or_default();
                return Err(cant(&format!("its {name}: {why}")));
            }
        };
        pyjson::parse(text).map_err(|why| cant(&format!("its {name}: {why}")))
    };
    let head = json_part(GMAP_JSON)?;
    if !head.is_object() {
        return Err("Its gmap.json isn't a document.".to_owned());
    }
    if names.iter().any(|n| n == GMAP_MODULE) && !truthy(head.get("damaged")) {
        let doc = json_part(GMAP_MODULE)?;
        if !doc.is_object() {
            return Err("Its module.json isn't a document.".to_owned());
        }
    }
    let mut wires = json!({});
    if names.iter().any(|n| n == GMAP_WIRES) {
        wires = json_part(GMAP_WIRES)?;
        let problem = wires_problem(&wires);
        if !problem.is_empty() {
            return Err(problem);
        }
    }
    for name in names.clone() {
        if name.starts_with(GMAP_OUTPUTS)
            && name.to_lowercase().ends_with(".json")
            && !json_part(&name)?.is_object()
        {
            return Err(format!("Its {name} isn't a JSON object."));
        }
    }
    // `testzip`: every member read through, the first bad CRC makes it damaged.
    for i in 0..zip.len() {
        let mut sink = Vec::new();
        let good = zip
            .by_index(i)
            .is_ok_and(|mut file| file.read_to_end(&mut sink).is_ok());
        if !good {
            return Err("It is damaged.".to_owned());
        }
    }
    Ok(if wires.is_object() { wires } else { json!({}) })
}

/// `library_rows`: every Device Library configuration that holds bindings, as rows.
pub fn library_rows(library: &Library, facts: &dyn UsageFacts) -> Result<Vec<SearchRow>, String> {
    let mut rows = Vec::new();
    for device in library.devices() {
        for setup in &device.setups {
            if !setup.holds.iter().any(|h| h == "bindings") {
                continue;
            }
            let wires = match setup_wires(library, &setup.key) {
                Ok(wires) => wires,
                Err(why) => {
                    log::info!(target: "system", "Search: configuration {}: {why}", setup.name);
                    continue;
                }
            };
            let made = setup_profile(&wires, &setup_uid(&device.guid, &device.name))?;
            let name = if setup.name.is_empty() {
                &device.name
            } else {
                &setup.name
            };
            let stamp = library
                .pack_path(&setup.key)
                .and_then(|path| stamp_ms_of(Path::new(&path)));
            rows.extend(stamped(
                profile_rows(
                    made.document(),
                    facts,
                    "library",
                    name,
                    &setup.pack,
                    &device.name,
                ),
                stamp,
            ));
        }
    }
    Ok(rows)
}

/// The Device Library as a source ([`SearchIndex::register_source`] "Device Library").
pub fn library_source(library: Arc<Library>, facts: Arc<dyn IndexFacts>) -> Lister {
    Arc::new(move || library_rows(&library, &*facts))
}

// ---- paths ---------------------------------------------------------------------------

/// `str(Path(path))` on Windows: one separator kind, no doubled separators, no "."
/// parts, no trailing separator.
pub fn py_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let (prefix, rest) = if let Some(rest) = text.strip_prefix("\\\\") {
        ("\\\\", rest)
    } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
        let (drive, rest) = text.split_at(2);
        if rest.starts_with('\\') {
            return format!("{drive}\\{}", parts(rest));
        }
        return format!("{drive}{}", parts(rest));
    } else if let Some(rest) = text.strip_prefix('\\') {
        ("\\", rest)
    } else {
        ("", text.as_str())
    };
    let joined = parts(rest);
    if prefix.is_empty() && joined.is_empty() {
        ".".to_owned()
    } else {
        format!("{prefix}{joined}")
    }
}

fn parts(text: &str) -> String {
    text.split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect::<Vec<_>>()
        .join("\\")
}

/// `Path.stem`.
fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}

/// `Path(path_key(path)).is_relative_to(path_key(folder))`.
fn is_inside(path: &str, folder: &str) -> bool {
    let (path, folder) = (refs::path_key(path), refs::path_key(folder));
    if folder.is_empty() {
        return false;
    }
    let base = folder.trim_end_matches('\\');
    path == folder || path == base || path.starts_with(&format!("{base}\\"))
}

/// `sorted(folder.rglob("*.xml"))` as Windows matches and orders them (case ignored).
fn xml_files(folder: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_xml = path
                .extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("xml"));
            if is_xml {
                out.push(path.clone());
            }
            let real_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
            if real_dir {
                walk(&path, out);
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, &mut found);
    found.sort_by_cached_key(|p| {
        py_path(p)
            .split('\\')
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    });
    found
}

// ---- the index -----------------------------------------------------------------------

/// A place to search: its rows, or why it failed (`Lister`; Python's exception).
pub type Lister = Arc<dyn Fn() -> Result<Vec<SearchRow>, String> + Send + Sync>;
/// A change notice (`on_change`, listeners).
pub type Callback = Arc<dyn Fn() + Send + Sync>;
/// A snapshot of the rows; it never changes once handed out.
pub type Rows = Arc<Vec<Arc<SearchRow>>>;

/// Where the index stands (`status()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// "ready" | "building"
    pub state: &'static str,
    pub done: usize,
    pub total: usize,
    /// (file path or source name, why).
    pub unreadable: Vec<(String, String)>,
}

/// What an index is made over.
pub struct IndexConfig {
    /// The profiles folder (`util.profiles_dir`), asked at each build.
    pub folder: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    pub facts: Arc<dyn IndexFacts>,
    /// What a profile read needs.
    pub ctx: LoadContext,
    pub clock: Arc<dyn Clock>,
    /// Where the index's threads are listed (the program's, or a test's own).
    pub registry: &'static Registry,
    /// The open profile ([`SearchIndex::build`] and the follow timer read it).
    pub open: Option<Arc<dyn OpenProfile>>,
    /// The Device Library: registered as the "Device Library" source (`library=True`).
    pub library: Option<Arc<Library>>,
}

impl IndexConfig {
    /// Real time, the program's threads, no open profile, no Library.
    pub fn new(
        folder: impl Fn() -> PathBuf + Send + Sync + 'static,
        facts: Arc<dyn IndexFacts>,
    ) -> Self {
        Self {
            folder: Arc::new(folder),
            facts,
            ctx: LoadContext::default(),
            clock: Arc::new(SystemClock),
            registry: threads::global(),
            open: None,
            library: None,
        }
    }
}

struct State {
    /// Registered sources, in the order first registered (a dict).
    sources: Vec<(String, Lister)>,
    /// Rows by part: "file:<path key>", "open", "source:<name>", in the order first
    /// added (a dict).
    parts: Vec<(String, Vec<Arc<SearchRow>>)>,
    open_key: String,
    snapshot: Rows,
    state: &'static str,
    done: usize,
    total: usize,
    unreadable: Vec<(String, String)>,
    generation: u64,
    /// The running build's stop request.
    stop: Arc<Event>,
    /// The ticket of the open rows shown.
    open_ticket: u64,
    /// The ticket of each file part's rows shown.
    file_tickets: HashMap<String, u64>,
    /// Each file part's path and the stamp (length, modified time) it was read at, so a
    /// window opening can tell which files are new, changed or gone without reading them.
    file_stamps: HashMap<String, (PathBuf, Option<FileStamp>)>,
}

/// A file's length and modified time (ns): what tells that it changed since it was read.
type FileStamp = (u64, u128);

fn stamp_of(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    let ns = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((meta.len(), ns))
}

/// A file's modified time as milliseconds since 1970 (what a row's `stamp_ms` holds).
fn stamp_ms_of(path: &Path) -> Option<u64> {
    let (_, ns) = stamp_of(path)?;
    u64::try_from(ns / 1_000_000).ok()
}

/// Rows with the time of the place they came from.
fn stamped(mut rows: Vec<SearchRow>, stamp_ms: Option<u64>) -> Vec<SearchRow> {
    for row in &mut rows {
        row.stamp_ms = stamp_ms;
    }
    rows
}

impl State {
    fn set_part(&mut self, key: String, rows: Vec<Arc<SearchRow>>) {
        match self.parts.iter_mut().find(|(k, _)| *k == key) {
            Some(part) => part.1 = rows,
            None => self.parts.push((key, rows)),
        }
    }

    /// `_assemble`: the snapshot from the parts; the open profile's rows stand in for its
    /// file's.
    fn assemble(&mut self) {
        let hidden = if self.open_key.is_empty() {
            String::new()
        } else {
            format!("file:{}", self.open_key)
        };
        let mut found: Vec<Arc<SearchRow>> = self
            .parts
            .iter()
            .find(|(k, _)| k == "open")
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default();
        let mut files: Vec<&(String, Vec<Arc<SearchRow>>)> = self
            .parts
            .iter()
            .filter(|(k, _)| k.starts_with("file:") && *k != hidden)
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, rows) in files {
            found.extend(rows.iter().cloned());
        }
        for (key, rows) in &self.parts {
            if key.starts_with("source:") {
                found.extend(rows.iter().cloned());
            }
        }
        self.snapshot = Arc::new(found);
    }

    fn note_problem(&mut self, shown: &str, problem: Option<(String, String)>) {
        self.unreadable.retain(|u| u.0 != shown);
        self.unreadable.extend(problem);
    }
}

#[derive(Default)]
struct Callbacks {
    on_change: Option<Callback>,
    listeners: Vec<Callback>,
}

/// The open profile's rows, computed while the profile was held.
struct OpenRows {
    ticket: u64,
    key: String,
    rows: Vec<Arc<SearchRow>>,
}

struct NoHistory;

impl ProfileHistory for NoHistory {
    fn record_save(
        &self,
        _path: &str,
        _before: Option<&str>,
        _text: &str,
        _by_api: &[crate::profile_model::InputKey],
    ) {
    }
}

/// Rows from every place Search looks; a thread-safe snapshot (`SearchIndex`).
pub struct SearchIndex {
    folder: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    facts: Arc<dyn IndexFacts>,
    ctx: LoadContext,
    clock: Arc<dyn Clock>,
    registry: &'static Registry,
    open: Option<Arc<dyn OpenProfile>>,
    state: Mutex<State>,
    callbacks: Mutex<Callbacks>,
    /// Builds start one at a time.
    building: Mutex<()>,
    idle: Event,
    tickets: AtomicU64,
    follow: Mutex<Option<TimerHandle>>,
    me: Weak<SearchIndex>,
}

impl SearchIndex {
    pub fn new(config: IndexConfig) -> Arc<Self> {
        let index = Arc::new_cyclic(|me| Self {
            folder: config.folder,
            facts: config.facts,
            ctx: config.ctx,
            clock: config.clock,
            registry: config.registry,
            open: config.open,
            state: Mutex::new(State {
                sources: Vec::new(),
                parts: Vec::new(),
                open_key: String::new(),
                snapshot: Arc::new(Vec::new()),
                state: "ready",
                done: 0,
                total: 0,
                unreadable: Vec::new(),
                generation: 0,
                stop: Arc::new(Event::new()),
                open_ticket: 0,
                file_tickets: HashMap::new(),
                file_stamps: HashMap::new(),
            }),
            callbacks: Mutex::new(Callbacks::default()),
            building: Mutex::new(()),
            idle: Event::new(),
            tickets: AtomicU64::new(1),
            follow: Mutex::new(None),
            me: me.clone(),
        });
        index.idle.set();
        if let Some(library) = config.library {
            index.register_source(
                "Device Library",
                library_source(library, Arc::clone(&index.facts)),
            );
        }
        index
    }

    /// The index as its threads hold it (None only while it is being dropped).
    fn arc(&self) -> Option<Arc<Self>> {
        self.me.upgrade()
    }

    // ---- plug-in point ----

    /// Adds a place to search: `lister()` gives rows (on a program thread). Read at the
    /// next build.
    pub fn register_source(&self, name: &str, lister: Lister) {
        let mut state = lock(&self.state);
        match state.sources.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = lister,
            None => state.sources.push((name.to_owned(), lister)),
        }
    }

    /// `callback()` after the rows change; it may be called on a program thread.
    #[cfg(test)]
    pub fn set_on_change(&self, callback: Option<Callback>) {
        lock(&self.callbacks).on_change = callback;
    }

    /// Drops the `set_on_change` callback if it is still `callback`.
    #[cfg(test)]
    pub fn clear_on_change(&self, callback: &Callback) {
        let mut callbacks = lock(&self.callbacks);
        if callbacks
            .on_change
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, callback))
        {
            callbacks.on_change = None;
        }
    }

    /// Another `callback()` after the rows change (Health); it may run on a program thread.
    pub fn add_listener(&self, callback: Callback) {
        let mut callbacks = lock(&self.callbacks);
        if !callbacks
            .listeners
            .iter()
            .any(|c| Arc::ptr_eq(c, &callback))
        {
            callbacks.listeners.push(callback);
        }
    }

    pub fn remove_listener(&self, callback: &Callback) {
        lock(&self.callbacks)
            .listeners
            .retain(|c| !Arc::ptr_eq(c, callback));
    }

    // ---- reading ----

    pub fn rows(&self) -> Rows {
        Arc::clone(&lock(&self.state).snapshot)
    }

    pub fn status(&self) -> Status {
        let state = lock(&self.state);
        Status {
            state: state.state,
            done: state.done,
            total: state.total,
            unreadable: state.unreadable.clone(),
        }
    }

    /// Waits (bounded, real time) for a build to end and its listeners to be told; true when it has.
    pub fn wait(&self, timeout: Duration) -> bool {
        self.idle.wait_timeout(timeout)
    }

    // ---- building ----

    /// Rebuilds everything with the open profile from the [`IndexConfig::open`] holder:
    /// the open profile here, the files and sources on a program thread.
    pub fn build(&self) {
        crate::trace_response::timed("list.search_index", || {
            let open = self.open_rows_from_holder();
            self.start_build(open);
        });
    }

    /// [`build`](Self::build) with this profile shown as open (None: no open profile).
    pub fn build_with(&self, open_profile: Option<&ProfileModel>) {
        crate::trace_response::timed("list.search_index", || {
            let open = self.open_rows(open_profile);
            self.start_build(open);
        });
    }

    fn start_build(&self, open: OpenRows) {
        let _one = lock(&self.building);
        let (generation, sources, stop) = {
            let mut state = lock(&self.state);
            state.stop.set();
            state.generation += 1;
            state.state = "building";
            state.done = 0;
            state.total = 0;
            state.unreadable.clear();
            // The open part stays: the newest open rows win by ticket.
            state.parts.retain(|(k, _)| k == "open");
            state.stop = Arc::new(Event::new());
            self.idle.clear();
            Self::apply_open(&mut state, open);
            (
                state.generation,
                state.sources.clone(),
                Arc::clone(&state.stop),
            )
        };
        self.notify();
        let Some(me) = self.arc() else {
            self.finish(generation);
            return;
        };
        let run_stop = Arc::clone(&stop);
        let started = self.registry.start(
            "Search index",
            move || me.run(generation, &sources, &run_stop),
            Some(threads::stop_on(&stop)),
        );
        if let Err(error) = started {
            log::error!(target: "system", "{error}");
            self.finish(generation);
        }
    }

    /// Asks a running build to end.
    pub fn stop(&self) {
        lock(&self.state).stop.set();
    }

    /// The open profile's rows again (call where the profile is held; debounced by the
    /// caller or [`profile_notice`](Self::profile_notice)); None: no open profile.
    pub fn rebuild_open(&self, profile: Option<&ProfileModel>) {
        crate::trace_response::timed("list.search_open", || {
            let open = self.open_rows(profile);
            self.set_open(open);
        });
    }

    /// [`rebuild_open`](Self::rebuild_open) with the holder's open profile.
    pub fn rebuild_open_from_holder(&self) {
        crate::trace_response::timed("list.search_open", || {
            let open = self.open_rows_from_holder();
            self.set_open(open);
        });
    }

    fn set_open(&self, open: OpenRows) {
        {
            let mut state = lock(&self.state);
            Self::apply_open(&mut state, open);
        }
        self.notify();
    }

    fn open_rows_from_holder(&self) -> OpenRows {
        let mut found = None;
        if let Some(holder) = &self.open {
            holder.with(&mut |profile| {
                found = Some(self.open_rows(profile.as_deref()));
            });
        }
        found.unwrap_or_else(|| self.open_rows(None))
    }

    fn open_rows(&self, profile: Option<&ProfileModel>) -> OpenRows {
        let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
        let Some(profile) = profile else {
            return OpenRows {
                ticket,
                key: String::new(),
                rows: Vec::new(),
            };
        };
        let fpath = profile.fpath().map(|p| p.to_string_lossy().into_owned());
        let key = fpath.as_deref().map(refs::path_key).unwrap_or_default();
        let name = fpath.as_deref().map_or_else(|| "Untitled".to_owned(), stem);
        let rows = stamped(
            profile_rows(
                profile.document(),
                &*self.facts,
                "open",
                &name,
                fpath.as_deref().unwrap_or(""),
                "",
            ),
            fpath.as_deref().and_then(|p| stamp_ms_of(Path::new(p))),
        );
        OpenRows {
            ticket,
            key,
            rows: rows.into_iter().map(Arc::new).collect(),
        }
    }

    fn apply_open(state: &mut State, open: OpenRows) {
        if open.ticket < state.open_ticket {
            return;
        }
        state.open_ticket = open.ticket;
        state.open_key = open.key;
        state.set_part("open".to_owned(), open.rows);
        state.assemble();
    }

    /// A profile file was written: its rows are read again on a program thread (returned,
    /// so a caller may wait for it). A file outside the folder is not searched: None.
    pub fn file_saved(&self, path: &Path) -> Option<ThreadHandle> {
        let folder = (self.folder)();
        if !is_inside(&path.to_string_lossy(), &folder.to_string_lossy()) {
            return None;
        }
        let me = self.arc()?;
        let path = path.to_path_buf();
        match self
            .registry
            .start("Search index re-read", move || me.reread(&path), None)
        {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    fn reread(&self, path: &Path) {
        let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
        let stamp = stamp_of(path);
        let (rows, problem) = if path.is_file() {
            self.read_file(path)
        } else {
            (Vec::new(), None)
        };
        let shown = py_path(path);
        {
            let mut state = lock(&self.state);
            if !Self::take_file(&mut state, path, ticket, stamp, rows) {
                return;
            }
            state.note_problem(&shown, problem);
            state.assemble();
        }
        self.notify();
    }

    /// Sets a file's part unless a newer read of it is already shown.
    fn take_file(
        state: &mut State,
        path: &Path,
        ticket: u64,
        stamp: Option<FileStamp>,
        rows: Vec<Arc<SearchRow>>,
    ) -> bool {
        let key = refs::path_key(&py_path(path));
        if state.file_tickets.get(&key).is_some_and(|t| *t > ticket) {
            return false;
        }
        state.file_tickets.insert(key.clone(), ticket);
        if path.is_file() {
            state
                .file_stamps
                .insert(key.clone(), (path.to_path_buf(), stamp));
        } else {
            state.file_stamps.remove(&key);
        }
        state.set_part(format!("file:{key}"), rows);
        true
    }

    /// The registered sources read again, and the profiles folder checked for files that are
    /// new, changed or gone since they were read (only those are read again; the check looks
    /// at each file's length and time, not its contents), on a program thread (returned, so a
    /// caller may wait for it): a Search or Health window opening sees setups saved and
    /// profiles copied in since the index was built. None while a build runs (it reads them
    /// itself).
    pub fn refresh_sources(&self) -> Option<ThreadHandle> {
        let (generation, sources) = {
            let state = lock(&self.state);
            if state.state == "building" {
                return None;
            }
            (state.generation, state.sources.clone())
        };
        let me = self.arc()?;
        match self.registry.start(
            "Search index sources",
            move || {
                me.read_new_files(generation);
                me.read_sources(generation, &sources);
            },
            None,
        ) {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    /// The profiles folder alone checked, as [`Self::refresh_sources`] does, on a program
    /// thread: an open Search window becoming active again. The listeners are told only when a
    /// file was new, changed or gone.
    pub fn refresh_files(&self) -> Option<ThreadHandle> {
        let generation = {
            let state = lock(&self.state);
            if state.state == "building" {
                return None;
            }
            state.generation
        };
        let me = self.arc()?;
        match self.registry.start(
            "Search index files",
            move || me.read_new_files(generation),
            None,
        ) {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    /// The profiles folder against what was read: files with no stamp or another one are
    /// read again, files that were read and are gone are dropped.
    fn read_new_files(&self, generation: u64) {
        let folder = (self.folder)();
        let found: Vec<(PathBuf, Option<FileStamp>)> = if folder.is_dir() {
            xml_files(&folder)
                .into_iter()
                .map(|p| {
                    let stamp = stamp_of(&p);
                    (p, stamp)
                })
                .collect()
        } else {
            Vec::new()
        };
        let stale: Vec<PathBuf> = {
            let state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            let mut stale: Vec<PathBuf> = found
                .iter()
                .filter(|(p, stamp)| {
                    state
                        .file_stamps
                        .get(&refs::path_key(&py_path(p)))
                        .is_none_or(|(_, seen)| seen != stamp)
                })
                .map(|(p, _)| p.clone())
                .collect();
            stale.extend(
                state
                    .file_stamps
                    .values()
                    .filter(|(p, _)| !found.iter().any(|(f, _)| f == p))
                    .map(|(p, _)| p.clone()),
            );
            stale
        };
        for path in stale {
            self.reread(&path);
        }
    }

    fn read_sources(&self, generation: u64, sources: &[(String, Lister)]) {
        for (name, lister) in sources {
            let Ok(rows) = call_lister(name, lister) else {
                continue;
            };
            let mut state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            state.set_part(format!("source:{name}"), rows);
            state.assemble();
        }
        self.notify();
    }

    fn run(&self, generation: u64, sources: &[(String, Lister)], stop: &Event) {
        let body = panic::catch_unwind(AssertUnwindSafe(|| {
            self.run_parts(generation, sources, stop);
        }));
        self.finish(generation);
        if let Err(payload) = body {
            panic::resume_unwind(payload);
        }
    }

    /// The build's `finally`: ready again, unless a newer build has started.
    fn finish(&self, generation: u64) {
        let ended = {
            let mut state = lock(&self.state);
            let ended = generation == state.generation;
            if ended {
                state.state = "ready";
            }
            ended
        };
        self.notify();
        if ended {
            // Idle only once the listeners have been told, so a `wait` that returns is not
            // followed by a late change notice. A newer build may have started meanwhile
            // (it clears `idle`): look again under the lock before setting it.
            let state = lock(&self.state);
            if generation == state.generation {
                self.idle.set();
            }
        }
    }

    fn run_parts(&self, generation: u64, sources: &[(String, Lister)], stop: &Event) {
        let folder = (self.folder)();
        let files = if folder.is_dir() {
            xml_files(&folder)
        } else {
            Vec::new()
        };
        {
            let mut state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            state.total = files.len() + sources.len();
        }
        let mut last = self.clock.monotonic();
        for path in &files {
            if stop.is_set() {
                return;
            }
            let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
            let stamp = stamp_of(path);
            let (rows, problem) = self.read_file(path);
            {
                let mut state = lock(&self.state);
                if generation != state.generation {
                    continue;
                }
                if Self::take_file(&mut state, path, ticket, stamp, rows) {
                    state.note_problem(&py_path(path), problem);
                }
                state.done += 1;
                state.assemble();
            }
            if self.clock.monotonic().saturating_sub(last) >= NOTIFY_EVERY {
                last = self.clock.monotonic();
                self.notify();
            }
        }
        for (name, lister) in sources {
            if stop.is_set() {
                return;
            }
            let (rows, problem) = match call_lister(name, lister) {
                Ok(rows) => (rows, None),
                Err(why) => (Vec::new(), Some((name.clone(), why))),
            };
            let mut state = lock(&self.state);
            if generation != state.generation {
                continue;
            }
            state.set_part(format!("source:{name}"), rows);
            state.note_problem(name, problem);
            state.done += 1;
            state.assemble();
        }
    }

    /// `_file`: a profile file's rows, or why it can't be read.
    fn read_file(&self, path: &Path) -> (Vec<Arc<SearchRow>>, Option<(String, String)>) {
        let shown = py_path(path);
        let mut reader = Profiles::new(
            Arc::new(DiskFiles {
                folder: PathBuf::new(),
                recent: Vec::new(),
            }),
            Arc::new(OpenSlot::new(None)),
            Arc::new(NoHistory),
        );
        reader.ctx = self.ctx.clone();
        match reader.read_profile(&shown) {
            Ok(profile) => {
                let rows = stamped(
                    profile_rows(
                        profile.document(),
                        &*self.facts,
                        "profile",
                        &stem(&shown),
                        &shown,
                        "",
                    ),
                    stamp_ms_of(path),
                );
                (rows.into_iter().map(Arc::new).collect(), None)
            }
            Err(why) => (Vec::new(), Some((shown, why))),
        }
    }

    fn notify(&self) {
        let callbacks: Vec<Callback> = {
            let held = lock(&self.callbacks);
            held.on_change
                .iter()
                .chain(&held.listeners)
                .cloned()
                .collect()
        };
        for callback in callbacks {
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| callback())) {
                log::error!(
                    target: "system",
                    "Search: change listener failed\n{}",
                    panic_text(payload.as_ref())
                );
            }
        }
    }

    // ---- following the open profile (`_follow_program`) ----

    /// A profile, binding, action, mode or can't-send notice: the open profile's rows are
    /// rebuilt [`FOLLOW_DELAY`] after the last one, on a timer thread, from the holder.
    pub fn profile_notice(&self) {
        let mut pending = lock(&self.follow);
        if let Some(timer) = pending.take() {
            timer.cancel();
        }
        let me = self.me.clone();
        *pending = Some(self.clock.call_after(
            "Search index follow",
            FOLLOW_DELAY,
            Box::new(move || {
                if let Some(index) = me.upgrade() {
                    index.rebuild_open_from_holder();
                }
            }),
        ));
    }
}

impl Drop for SearchIndex {
    fn drop(&mut self) {
        let follow = lock(&self.follow).take();
        if let Some(timer) = follow {
            timer.cancel();
        }
        lock(&self.state).stop.set();
    }
}

/// A source's rows; its error (or panic) logged as Python logs the exception.
fn call_lister(name: &str, lister: &Lister) -> Result<Vec<Arc<SearchRow>>, String> {
    let result = match panic::catch_unwind(AssertUnwindSafe(|| lister())) {
        Ok(result) => result,
        Err(payload) => Err(panic_text(payload.as_ref())),
    };
    match result {
        Ok(rows) => Ok(rows.into_iter().map(Arc::new).collect()),
        Err(why) => {
            log::error!(target: "system", "Search: source {name} failed\n{why}");
            Err(if why.is_empty() {
                "Exception".to_owned()
            } else {
                why
            })
        }
    }
}

// ---- the program's one index ---------------------------------------------------------

static DEFAULT: Mutex<Option<Arc<SearchIndex>>> = Mutex::new(None);

/// The program's one index (`default_index`), made by `make` and built (with the open
/// profile from its holder) on the first call. The app sends its profile, binding,
/// action, mode and can't-send notices to [`SearchIndex::profile_notice`] (Python's
/// `_follow_program`), so the toolbar's Health count stays current from start-up.
pub fn default_index(make: impl FnOnce() -> Arc<SearchIndex>) -> Arc<SearchIndex> {
    let (index, made) = {
        let mut held = lock(&DEFAULT);
        match &*held {
            Some(index) => (Arc::clone(index), false),
            None => {
                let index = make();
                *held = Some(Arc::clone(&index));
                (index, true)
            }
        }
    };
    if made {
        index.build();
    }
    index
}

/// The program's index when one has been made.
pub fn current_index() -> Option<Arc<SearchIndex>> {
    lock(&DEFAULT).clone()
}

/// A profile file was saved (a profile save, `library_profiles` `save_profile`): the
/// index, when there is one, reads it again.
pub fn note_saved(path: &Path) {
    if let Some(index) = current_index() {
        index.file_saved(path);
    }
}

#[cfg(test)]
fn forget_default() {
    *lock(&DEFAULT) = None;
}
