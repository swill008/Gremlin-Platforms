// SPDX-License-Identifier: GPL-3.0-only

//! The `.gmap` build chain (R-GMAP): `gremlin/modules/device_zip.py` `build_gmap` and its
//! helpers, `gremlin/device_pack.py` `_collect_wires`, and the first half of the Device
//! Library's `_keep` (`_build`, `_with_folder`, `_contents`) in
//! `gremlin/device_library.py`. No UI, no disk, no Windows calls: everything outside the
//! profile comes through [`GmapEnv`] (the module store and the output modules) and
//! [`WireEnv`] (what the wires' labels and permanent ids read), which the app implements
//! and tests fake.
//!
//! Spec: `claude/program-map/10-device-library.md` (D-03-DEVICE-FOLDERS, D-10-GMAP-SETUPS;
//! S18, S20a, S60, S63) and 08 S111 (Export makes the same zip).
//!
//! What is the same as Python: the entries (names, JSON text with `indent=2`, the
//! final newline, `ensure_ascii`), the label's keys and their order, the wires (modes,
//! lines, input blocks, actions, outputs, tree, OSC rows), the damaged-module path, the
//! `exact/` copy of the folder and `_contents`.
//!
//! What differs (reported on page 14):
//! - Zip timestamps and compression bytes are the Rust zip writer's; the entries' contents
//!   are the same. Pictures are written in sorted order (Python iterates a set, so its
//!   order is not fixed).
//! - Actions are written as Python's `to_xml()` does through the write hooks the actions
//!   crate registers with `ActionRules` (`gmap_write/`); a type with no hook is written as
//!   far as [`normal_action`]'s XML-only fallback goes. The hooks have no environment: a
//!   Logical Device or OSC reference is kept as saved (see RUST-GMAP-DIFFS on page 14).

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{json, Map, Value};

use crate::file_refs::{kept, Kept, SOUNDS};
use crate::library::{clean, SetupDraft, DAMAGED_PART, HOLDS, PARTS};
use crate::library_copy::{with_folder, CurrentPack, ProfilePort};
use crate::pack_refs::{refs_of, rewrite, FileMoves, PackRef, RefMoves};
use crate::profile_model::actions::{child_ids, et_tostring, property};
use crate::profile_model::{normalize_uuid, ActionRules, ProfileModel, WriteCtx, Written};
use crate::profile_xml::{input_element, Element, Input, Node};
use crate::py_repr::float_repr;
use crate::stores::DevicePack;

pub use crate::json_value::truthy_opt as truthy;

pub const GMAP_JSON: &str = "gmap.json";
pub const GMAP_FORMAT: &str = "gremlin-device";
pub const MODULE_JSON: &str = "module.json";
pub const TEMPLATE_JSON: &str = "template.json";
pub const PICTURES: &str = "pictures/";
pub const WIRES_ENTRY: &str = "bindings/wires.json";
pub const OUTPUTS: &str = "bindings/outputs/";
/// An autosave's whole folder, exactly (`device_library.EXACT_ENTRY`).
pub const EXACT_ENTRY: &str = "exact/";
/// The device's background picture the map composite makes (`store.DEVICE_PHOTO`).
pub const DEVICE_PHOTO: &str = "device-photo.png";
const DEVICE_IMAGE_KEY: &str = "deviceImage";
const NO_FILE: &str = "This device has no module file yet, so there's nothing to export.";

pub type Members = Vec<(String, Vec<u8>)>;

// ---- environment ------------------------------------------------------------------

/// A device's module file as the store reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleSource {
    /// The file's bytes exactly.
    pub bytes: Vec<u8>,
    /// `store.read_path`: the document, `{}` when damaged.
    pub doc: Value,
    /// `store.damage_of`: "" or why it can't be read.
    pub damaged: String,
    /// The read failed because another program holds the file (decided from the I/O error,
    /// not from `damaged`'s words): not damaged, only busy for a moment (G14).
    pub busy: bool,
}

/// An output module the wires send to (`device_zip._output_doc`'s inputs).
#[derive(Debug, Clone, PartialEq)]
pub struct OutputModule {
    /// `store.match_known_device(name)["guid"]` ("" when none).
    pub guid: String,
    /// Its folder's name.
    pub slug: String,
    /// Its module document (never empty).
    pub doc: Value,
}

/// An OSC reference as `osc_persist.resolve_osc_reference` answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OscResolved {
    /// The input's current (type word, number).
    pub ident: Option<(String, i64)>,
    pub uid: Option<String>,
}

/// What the wires read outside the profile.
pub trait WireEnv {
    /// `output.vjoy_module_name`: the output module that drives this vJoy ("" none).
    fn vjoy_module_name(&self, vjoy: i64) -> String;
    /// `output.vjoy_allows`.
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool;
    /// `LogicalDevice().uid_of(kind, number)`.
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String>;
    /// `resolve_osc_reference(uid, kind, number)`.
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved;
    /// `osc_rows().to_dict()["inputs"]`.
    fn osc_rows(&self) -> Vec<Value>;
    /// `LogicalDevice().identifier_of_uid(uid)`: the control's current (type word, number).
    fn logical_identifier_of_uid(&self, _uid: &str) -> Option<(String, i64)> {
        None
    }
    /// The name of the OSC target with this id (`osc_device_file.read_targets()`); None:
    /// no such target.
    fn osc_target_name(&self, _id: &str) -> Option<String> {
        None
    }
    /// The keyboard layout (`keyboard`'s Windows calls); None: no key is found, as when
    /// `key_from_code` raises.
    fn key_layout(&self) -> Option<&dyn crate::keys::KeyLayout> {
        None
    }
    /// The Send OSC target with this id as OSC's file has it (`osc_device_file.read_targets()`):
    /// its name, host and port; None: no such target. Export writes it to `oscTargets`.
    fn osc_target(&self, _id: &str) -> Option<OscTargetInfo> {
        None
    }
    /// The id of the vJoy device with this number, "" when it is not listed
    /// (`pairing._vjoy_guid`): the profile keeps a vJoy used as an input under it.
    fn vjoy_guid(&self, _vjoy: i64) -> String {
        String::new()
    }
}

/// A Send OSC target as `bindings/wires.json`'s `oscTargets` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscTargetInfo {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: i64,
}

/// The module store and the program, for `build_gmap` and the library's `_build`.
pub trait GmapEnv: WireEnv {
    /// `store.shown_name_of`.
    fn shown_name_of(&self, name: &str, guid: &str) -> String;
    /// `store.id_key`.
    fn id_key(&self, name: &str, guid: &str) -> String;
    /// `store.direction_for`.
    fn direction_for(&self, name: &str, guid: &str) -> String;
    /// `util.get_code_version()`.
    fn code_version(&self) -> String;
    /// `datetime.now().isoformat(timespec="seconds")`.
    fn now_iso(&self) -> String;
    /// The device folder's name (`store.device_dir(...).name`), for messages.
    fn folder_name(&self, name: &str, guid: &str) -> String;
    /// The device's module file (its own folder by id); None when it has none.
    fn module_source(&self, name: &str, guid: &str) -> Option<ModuleSource>;
    /// A picture of the device's folder (`rel` is `pictures/<file>`).
    fn picture(&self, name: &str, guid: &str, rel: &str) -> Option<Vec<u8>>;
    /// A picture the module names by the reference as it is stored: an absolute path, a
    /// `file:` URL, or a picture the program ships. Its bytes; None when it can't be read.
    /// Export copies it into the file as `pictures/<name>` (D-XI-FIXES 9).
    fn source_picture(&self, _name: &str, _guid: &str, _stored: &str) -> Option<Vec<u8>> {
        None
    }
    /// A sound an action plays, by its path as it is stored (`device_sounds::sound_file`); None
    /// when it can't be read (08 S136).
    fn sound(&self, _stored: &str) -> Option<Vec<u8>> {
        None
    }
    /// Every file of the device folder: (path in it with `/`, bytes); `Err` is the
    /// message Python gives. Order does not matter, [`build_setup`] sorts.
    fn folder_files(&self, name: &str, guid: &str) -> Result<Members, String>;
    /// `registry.is_output_name`.
    fn is_output_name(&self, name: &str) -> bool;
    /// `store.makes_device_photo(doc)`.
    fn makes_device_photo(&self, doc: &Value) -> bool;
    /// `device_zip._output_doc`'s store reads; None: no such module or it is empty.
    fn output_module(&self, name: &str) -> Option<OutputModule>;
    /// A picture of that output module's folder.
    fn output_picture(&self, name: &str, rel: &str) -> Option<Vec<u8>>;
}

// ---- Python values -------------------------------------------------------------------

fn str_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(true)) => "True".into(),
        Some(Value::Bool(false)) => "False".into(),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => i.to_string(),
            None => n.as_f64().map(float_repr).unwrap_or_default(),
        },
        Some(other) => other.to_string(),
    }
}

/// Python `json.dumps(value, indent=2)` (`ensure_ascii`, keys in insertion order).
pub fn dumps_indent2(value: &Value) -> String {
    dumps_indent(value, 2)
}

/// Python `json.dumps(value, indent=step)` (`ensure_ascii`, keys in insertion order).
pub fn dumps_indent(value: &Value, step: usize) -> String {
    crate::pyjson::dumps(value, &crate::pyjson::Style::indent(step))
}

/// `json.dumps(value, indent=2) + "\n"` as bytes: what every JSON entry holds.
fn entry_json(value: &Value) -> Vec<u8> {
    let mut text = dumps_indent2(value);
    text.push('\n');
    text.into_bytes()
}

// ---- picture references (store.normal_ref and friends) -------------------------------

/// `store._is_outside_ref`: a `file:` URL or an absolute path.
pub fn is_outside_ref(text: &str) -> bool {
    if text.to_lowercase().starts_with("file:") {
        return true;
    }
    // Windows `Path(text).is_absolute()`: a drive and a root, or a UNC path.
    let b = text.as_bytes();
    if text.starts_with("\\\\") || text.starts_with("//") {
        return true;
    }
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// `Path(text).name` for a "/"-or-"\"-separated text.
fn last_name(text: &str) -> String {
    text.replace('\\', "/")
        .split('/')
        .rfind(|p| !p.is_empty() && *p != ".")
        .unwrap_or("")
        .to_owned()
}

/// `store.picture_ref`.
pub fn picture_ref(name: &str) -> String {
    format!("pictures/{}", last_name(name))
}

/// `store.normal_ref`: any stored picture reference as `pictures/<file name>`; a `file:`
/// URL or an absolute path stays as it is.
pub fn normal_ref(stored: &str) -> String {
    let text = stored.trim();
    if text.is_empty() {
        return String::new();
    }
    if is_outside_ref(text) {
        return text.to_owned();
    }
    let name = last_name(text);
    if name.is_empty() {
        String::new()
    } else {
        picture_ref(&name)
    }
}

/// `device_zip._picture_name`: the file name a `pictures/<file>` ref stands for ("" for
/// anything else).
pub fn picture_name(reference: &str) -> String {
    let text = reference.replace('\\', "/");
    let Some(name) = text.strip_prefix(PICTURES) else {
        return String::new();
    };
    if name.is_empty() || name.contains('/') {
        String::new()
    } else {
        name.to_owned()
    }
}

/// `store._layer_refs`: the picture layers a document names, sorted.
pub fn layer_refs_of(doc: &Value) -> Vec<String> {
    let mut refs = BTreeSet::new();
    if doc.is_object() {
        layer_refs(doc.get("nodes"), &mut refs);
    } else {
        // A bare node list.
        layer_refs(Some(doc), &mut refs);
    }
    refs.into_iter().collect()
}

/// The pictures a map's layers (`nodes`) name, as stored, added to `refs`.
pub(crate) fn layer_refs(nodes: Option<&Value>, refs: &mut BTreeSet<String>) {
    fn walk(value: &Value, refs: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                let image = map.get("shape").and_then(Value::as_str) == Some("image")
                    || map.get("kind").and_then(Value::as_str) == Some("image");
                if image && truthy(map.get("src")) {
                    refs.insert(str_of(map.get("src")).trim().to_owned());
                }
                for inner in map.values() {
                    walk(inner, refs);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    walk(inner, refs);
                }
            }
            _ => {}
        }
    }
    if let Some(nodes) = nodes {
        walk(nodes, refs);
    }
    refs.remove("");
}

/// `store.device_image_ref`.
pub fn device_image_ref(doc: &Value) -> String {
    match doc.get(DEVICE_IMAGE_KEY) {
        Some(Value::String(s)) => normal_ref(s),
        _ => String::new(),
    }
}

fn is_background(node: &Value) -> bool {
    node.get("plane").and_then(Value::as_str) == Some("background")
}

/// `store.visible_background`: whether the map has a background node that is not hidden.
fn has_visible_background(doc: &Value) -> bool {
    doc.get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes
                .iter()
                .any(|n| n.is_object() && is_background(n) && !truthy(n.get("hidden")))
        })
}

/// `store.device_photo_ref`: the bottom background picture, "" when none.
pub fn device_photo_ref(doc: &Value) -> String {
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return String::new();
    };
    nodes
        .iter()
        .find(|n| is_background(n) && n.get("shape").and_then(Value::as_str) == Some("image"))
        .map(|n| normal_ref(&str_of(n.get("src"))))
        .unwrap_or_default()
}

/// `store.named_refs`: the pictures a module document names, as stored, with
/// `store.makes_device_photo` given as a function. A sorted set (Python's is a hash set).
pub fn named_refs_with(doc: &Value, makes_photo: &dyn Fn(&Value) -> bool) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    if !doc.is_object() {
        return refs;
    }
    layer_refs(doc.get("nodes"), &mut refs);
    let image = device_image_ref(doc);
    if !image.is_empty() {
        refs.insert(image);
    }
    if has_visible_background(doc) && makes_photo(doc) {
        refs.insert(picture_ref(DEVICE_PHOTO));
    }
    refs
}

/// `device_zip.replace_strings`: every string that is a key of `mapping` replaced.
pub fn replace_strings(value: &Value, mapping: &HashMap<String, String>) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), replace_strings(v, mapping)))
                .collect(),
        ),
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| replace_strings(v, mapping)).collect())
        }
        Value::String(s) => match mapping.get(s) {
            Some(new) => Value::String(new.clone()),
            None => value.clone(),
        },
        _ => value.clone(),
    }
}

/// `device_zip._normal_doc`: the doc with every picture it names as `pictures/<file>`, and
/// those refs (each once), with `store.makes_device_photo` given as a function.
pub fn normal_doc_with(doc: &Value, makes_photo: &dyn Fn(&Value) -> bool) -> (Value, Vec<String>) {
    let mapping: HashMap<String, String> = named_refs_with(doc, makes_photo)
        .into_iter()
        .map(|r| {
            let n = normal_ref(&r);
            (r, n)
        })
        .collect();
    let mut refs: Vec<String> = Vec::new();
    let mut ordered: Vec<(&String, &String)> = mapping.iter().collect();
    ordered.sort();
    for (_, new) in ordered {
        if !refs.contains(new) {
            refs.push(new.clone());
        }
    }
    (replace_strings(doc, &mapping), refs)
}

/// `device_zip.braced_guid`.
#[cfg(test)]
pub fn braced_guid(text: &str) -> String {
    let h: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '{' | '}' | '-'))
        .collect::<String>()
        .to_uppercase();
    let at = |a: usize, b: usize| h.chars().skip(a).take(b - a).collect::<String>();
    format!(
        "{{{}-{}-{}-{}-{}}}",
        at(0, 8),
        at(8, 12),
        at(12, 16),
        at(16, 20),
        h.chars().skip(20).collect::<String>()
    )
}

/// `device_zip.guid_like`: text is a device id (not a `name:` key).
#[cfg(test)]
pub fn guid_like(text: &str) -> bool {
    let plain: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '{' | '}' | '-'))
        .collect();
    plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit())
}

mod actions;
mod build;
mod collect;
mod setup;
mod wires;

pub use actions::read_back;
pub use build::{gmap_members_report, GmapOptions};
pub use collect::{collect_wires, collect_wires_report, Collected};
pub use setup::{build_setup, contents, current_pack, keep_drafts, KeepRequest};
pub use wires::mode_name;
pub(crate) use wires::{action_library, guid_hex, wire_dests};

use actions::normal_action;
use build::gmap_members;
use collect::{left_out_text, walk};
use wires::{only_modes, property_text, vjoy_label, wire_vjoys, xbox_label};

#[cfg(test)]
use build::{free_picture_name, safe_picture_file};
#[cfg(test)]
use collect::with_logical_uids;
#[cfg(test)]
use wires::uuid_matches;

pub mod template;

#[cfg(test)]
mod share_sounds_tests;
#[cfg(test)]
mod template_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod xi_fix_x3_tests;
