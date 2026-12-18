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
use crate::stores::{python_float_text, DevicePack};

pub const GMAP_JSON: &str = "gmap.json";
pub const GMAP_FORMAT: &str = "gremlin-device";
pub const GMAP_VERSION: i64 = 1;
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
/// `gremlin.modules.ids.OSC`.
const OSC_DEVICE: &str = "a7c3e91b4d2f4e189b062f8c1d5a6e70";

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

/// [`WireEnv`] as the actions' write hooks see it (`WriteEnv`), with the key tables
/// Python keeps in `keyboard`'s globals (one set for the whole build).
struct HookEnv<'a> {
    env: &'a dyn WireEnv,
    keys: std::cell::RefCell<crate::keys::KeyTables>,
}

impl crate::profile_model::WriteEnv for HookEnv<'_> {
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.env.logical_identifier_of_uid(uid)
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.env.logical_uid_of(kind, number)
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        self.env.osc_resolve(uid, kind, number)
    }
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.env.osc_target_name(id)
    }
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Option<crate::keys::Key> {
        let layout = self.env.key_layout()?;
        self.keys
            .borrow_mut()
            .key_from_code(layout, scan_code, is_extended)
            .ok()
    }
    fn key_from_name(&self, name: &str) -> Option<crate::keys::Key> {
        let layout = self.env.key_layout()?;
        self.keys.borrow_mut().key_from_name(layout, name).ok()
    }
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

/// Python truthiness of a JSON value.
pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn str_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(true)) => "True".into(),
        Some(Value::Bool(false)) => "False".into(),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => i.to_string(),
            None => n.as_f64().map(python_float_text).unwrap_or_default(),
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
        layer_refs(doc, &mut refs);
    } else if let Some(nodes) = Some(doc) {
        // A bare node list (`{"nodes": nodes}`).
        layer_refs(&serde_json::json!({ "nodes": nodes }), &mut refs);
    }
    refs.into_iter().collect()
}

fn layer_refs(doc: &Value, refs: &mut BTreeSet<String>) {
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
    if let Some(nodes) = doc.get("nodes") {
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
    layer_refs(doc, &mut refs);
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
pub fn guid_like(text: &str) -> bool {
    let plain: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '{' | '}' | '-'))
        .collect();
    plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit())
}

// ---- wires: only_modes -------------------------------------------------------------

/// `device_zip._mode_name`.
pub fn mode_name(mode: &Value) -> String {
    let name = mode.get("name");
    if truthy(name) {
        str_of(name)
    } else {
        "Default".to_owned()
    }
}

/// `device_zip._action_id`: an action block's own id, lower case ("" when unreadable).
fn action_id(block: &str) -> String {
    roxmltree::Document::parse(block)
        .ok()
        .and_then(|d| d.root_element().attribute("id").map(str::to_lowercase))
        .unwrap_or_default()
}

/// Every `8-4-4-4-12` hex id in the text (Python `_UUID_RE.findall`), lower case.
fn uuid_matches(text: &str) -> Vec<String> {
    const PATTERN: [usize; 5] = [8, 4, 4, 4, 12];
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let mut at = i;
        let mut ok = true;
        for (n, len) in PATTERN.iter().enumerate() {
            if n > 0 {
                if bytes.get(at) != Some(&b'-') {
                    ok = false;
                    break;
                }
                at += 1;
            }
            if at + len > bytes.len() || !bytes[at..at + len].iter().all(u8::is_ascii_hexdigit) {
                ok = false;
                break;
            }
            at += len;
        }
        if ok {
            found.push(text[i..at].to_lowercase());
            i = at;
        } else {
            i += 1;
        }
    }
    found
}

/// `device_zip._ids_in`: every id a block names, its own left out.
fn ids_in(block: &str) -> Vec<String> {
    let own = action_id(block);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in uuid_matches(block) {
        if id != own && seen.insert(id.clone()) {
            out.push(id);
        }
    }
    out
}

fn block_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => str_of(Some(other)),
    }
}

/// `device_zip.only_modes`: the wires with only these modes' inputs (None: all), the tree
/// entries above them, the actions those inputs reach and the OSC rows they use.
pub fn only_modes(wires: &Value, modes: Option<&[String]>) -> Value {
    let Some(modes) = modes else {
        return wires.clone();
    };
    let list = |key: &str| -> Vec<Value> {
        wires
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let keep: Vec<Value> = list("modes")
        .into_iter()
        .filter(|m| modes.contains(&mode_name(m)))
        .collect();
    let mut out = wires.as_object().cloned().unwrap_or_default();
    out.insert("modes".into(), Value::Array(keep.clone()));
    let tree = wires
        .get("tree")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut kept_tree = Map::new();
    let mut pending: Vec<String> = keep.iter().map(mode_name).collect();
    while let Some(name) = pending.pop() {
        if kept_tree.contains_key(&name) || !tree.contains_key(&name) {
            continue;
        }
        let parent = tree[&name].clone();
        kept_tree.insert(name, parent.clone());
        if truthy(Some(&parent)) {
            pending.push(str_of(Some(&parent)));
        }
    }
    out.insert("tree".into(), Value::Object(kept_tree));
    let blocks: Vec<String> = keep
        .iter()
        .flat_map(|m| {
            m.get("inputs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .map(|b| block_text(&b))
        .collect();
    let actions = list("actions");
    let mut by_id: HashMap<String, &Value> = HashMap::new();
    for a in &actions {
        by_id.insert(action_id(&block_text(a)), a);
    }
    let mut wanted: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = blocks.iter().flat_map(|b| ids_in(b)).collect();
    while let Some(ident) = pending.pop() {
        if !wanted.insert(ident.clone()) {
            continue;
        }
        if let Some(action) = by_id.get(&ident) {
            pending.extend(ids_in(&block_text(action)));
        }
    }
    let kept_actions: Vec<Value> = actions
        .iter()
        .filter(|a| wanted.contains(&action_id(&block_text(a))))
        .cloned()
        .collect();
    let kept_text: String = kept_actions
        .iter()
        .map(block_text)
        .collect::<Vec<_>>()
        .join("\n");
    out.insert("actions".into(), Value::Array(kept_actions));
    // The OSC rows and Send OSC targets the kept inputs and actions use.
    let used = format!("{}\n{kept_text}", blocks.join("\n"));
    for (key, field) in [("osc", "uid"), ("oscTargets", "id")] {
        if !truthy(wires.get(key)) {
            continue;
        }
        let rows: Vec<Value> = list(key)
            .into_iter()
            .filter(|row| !row.is_object() || used.contains(&str_of(row.get(field))))
            .collect();
        if rows.is_empty() {
            out.remove(key);
        } else {
            out.insert(key.into(), Value::Array(rows));
        }
    }
    Value::Object(out)
}

// ---- wires: collect_wires -------------------------------------------------------------

/// `pairing.parse_guid` as a comparison key: 32 lower-case hex digits (None when the text
/// is not a UUID). The one copy (Device Pack export uses it too).
pub(crate) fn guid_hex(text: &str) -> Option<String> {
    let t = crate::pytext::strip(text).trim_matches(['{', '}']);
    let t = t.strip_prefix("urn:uuid:").unwrap_or(t);
    let hex: String = t.chars().filter(|c| *c != '-').collect();
    (hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_lowercase())
}

fn property_text(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

fn axis_short(number: i64) -> String {
    match number {
        1 => "X".into(),
        2 => "Y".into(),
        3 => "Z".into(),
        4 => "Rx".into(),
        5 => "Ry".into(),
        6 => "Rz".into(),
        7 => "S1".into(),
        8 => "S2".into(),
        n => format!("A{n}"),
    }
}

/// `wiring.XBOX_SHORT`.
fn xbox_short(value: &str) -> Option<&'static str> {
    Some(match value {
        "left_stick_x" => "LSX",
        "left_stick_y" => "LSY",
        "right_stick_x" => "RSX",
        "right_stick_y" => "RSY",
        "left_trigger" => "LT",
        "right_trigger" => "RT",
        "a" => "A",
        "b" => "B",
        "x" => "X",
        "y" => "Y",
        "left_shoulder" => "LB",
        "right_shoulder" => "RB",
        "left_thumb" => "LS",
        "right_thumb" => "RS",
        "start" => "Str",
        "back" => "Bak",
        "guide" => "G",
        "dpad_up" => "U",
        "dpad_down" => "D",
        "dpad_left" => "L",
        "dpad_right" => "R",
        "dpad" => "Hat",
        _ => return None,
    })
}

/// Where a Map to vJoy action sends to: the vJoy, the kind of control ("axis", "hat",
/// "button"), its number and the words "vJoy 2 X"; None when its properties can't be read
/// (Python `except (TypeError, ValueError): continue`).
fn vjoy_target(action: &Element) -> Option<(i64, &'static str, i64, String)> {
    let id = crate::pyfloat::python_int(&property_text(action, "vjoy-device-id")?)?;
    let number = crate::pyfloat::python_int(&property_text(action, "vjoy-input-id")?)?;
    let kind_text = property_text(action, "vjoy-input-type")?
        .trim()
        .to_lowercase();
    // Map to vJoy treats keys as buttons.
    let kind = match kind_text.as_str() {
        "axis" => "axis",
        "hat" => "hat",
        "button" | "key" => "button",
        _ => "",
    };
    let short = match kind {
        "axis" => axis_short(number),
        "hat" => format!("H{number}"),
        _ => format!("B{number}"),
    };
    Some((id, kind, number, format!("vJoy {id} {short}")))
}

/// `wiring.vjoy_dest(.., short=True)` of a Map to vJoy action, with the exporting PC's word
/// about its output module (the stored fallback line).
fn vjoy_label(action: &Element, env: &dyn WireEnv) -> Option<String> {
    let (id, kind, number, text) = vjoy_target(action)?;
    if env.vjoy_module_name(id).is_empty() {
        return Some(format!("{text} (no output module)"));
    }
    if !env.vjoy_allows(id, kind, number) {
        return Some(format!("{text} (not claimed)"));
    }
    Some(text)
}

/// The actions of a file's wires by id, to work wire sentences out from ([`wire_dests`]).
pub(crate) fn action_library(blocks: &[String]) -> HashMap<String, Element> {
    blocks
        .iter()
        .filter_map(|block| crate::profile_xml::parse_element(block).ok())
        .map(|action| (normalize_uuid(action.attribute("id").unwrap_or("")), action))
        .collect()
}

/// Where the actions an input block reaches send to ("vJoy 2 X", "Xbox 1 A"), worked out from
/// the actions as they will be on the importing PC (08 S120). No word about an output module:
/// that is a fact about the PC that wrote the file.
pub(crate) fn wire_dests(input_block: &str, library: &HashMap<String, Element>) -> Vec<String> {
    let mut reached: Vec<&Element> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for id in uuid_matches(input_block) {
        if let Some(root) = library.get(&normalize_uuid(&id)) {
            walk(library, root, &mut seen, &mut reached);
        }
    }
    reached
        .into_iter()
        .filter_map(|action| match action.attribute("type") {
            Some("map-to-vjoy") => vjoy_target(action).map(|t| t.3),
            Some("map-to-xbox") => xbox_label(action),
            _ => None,
        })
        .collect()
}

/// `wiring.xbox_dest(.., short=True)` of a Map to Xbox action.
fn xbox_label(action: &Element) -> Option<String> {
    let pad: i64 = property_text(action, "xbox-device-id")
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let value = crate::usages::actions::xbox_target_of(action);
    // Always a known target here, so it always has a short name.
    let short = xbox_short(&value).unwrap_or("A").to_owned();
    Some(format!("Xbox {pad} {short}"))
}

// ---- actions as Python writes them ----------------------------------------------------

/// The id lists of a container action in `get_actions()` order (`_valid_selectors`).
fn container_names(tag: &str) -> Option<&'static [&'static str]> {
    Some(match tag {
        "axis-delta" => &["positive-actions", "negative-actions"],
        "condition" => &["true-actions", "false-actions"],
        "double-tap" => &["single-actions", "double-actions"],
        "dual-axis-deadzone" => &["output1-actions", "output2-actions"],
        "split-axis" => &["lower-actions", "upper-actions"],
        "tempo" => &["long-actions", "short-actions"],
        _ => return None,
    })
}

/// Hat Buttons' directions in the order Python builds them for 4 or 8 buttons.
fn hat_directions(count: &str) -> &'static [&'static str] {
    if count.trim() == "8" {
        &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ]
    } else {
        &["North", "East", "South", "West", "Center"]
    }
}

/// The `n` of a `chain-<n>` element name.
fn chain_number(tag: &str) -> Option<u64> {
    let rest = tag.strip_prefix("chain-")?;
    (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        .then(|| rest.parse().ok())
        .flatten()
}

/// Puts the elements picked by `rank` (Some(position)) into rank order, in the slots they
/// held (stable).
fn reorder_slots(action: &mut Element, rank: impl Fn(&Element) -> Option<usize>) {
    let slots: Vec<usize> = action
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::Element(e) if rank(e).is_some()))
        .map(|(i, _)| i)
        .collect();
    let mut picked: Vec<Node> = slots.iter().map(|i| action.children[*i].clone()).collect();
    picked.sort_by_key(|n| match n {
        Node::Element(e) => rank(e).unwrap_or(usize::MAX),
        Node::Text(_) => usize::MAX,
    });
    for (slot, node) in slots.into_iter().zip(picked) {
        action.children[slot] = node;
    }
}

/// A typed property's text as Python `read_property` reads it: the first property of that
/// name, and None (the caller's default) unless it has that type.
fn typed_property(action: &Element, name: &str, kind: &str) -> Option<String> {
    let found = action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))?;
    if found.attribute("type") != Some(kind) {
        return None;
    }
    found.child("value").and_then(Element::text)
}

/// `util.parse_bool` as a profile property reads it (a bad value reads as the default).
fn bool_text(text: &str) -> Option<bool> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        return match text.parse::<u64>() {
            Ok(0) => Some(false),
            Ok(1) => Some(true),
            _ => None,
        };
    }
    match text.to_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// `MapToXboxData._from_xml` then `_to_xml`: the four properties it writes, the device
/// number clamped to 1-4 and the target as `XboxTarget.from_string` reads it (an unknown
/// one becomes A).
fn xbox_rebuilt(action: &Element) -> Element {
    let pad: i64 = typed_property(action, "xbox-device-id", "int")
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let target = crate::usages::actions::xbox_target_of(action);
    let inverted = typed_property(action, "button-inverted", "bool")
        .and_then(|t| bool_text(&t))
        .unwrap_or(false);
    let range = match typed_property(action, "trigger-range", "string").as_deref() {
        Some("upper") => "upper",
        _ => "full",
    };
    let mut node = Element::new("action");
    node.attributes = action.attributes.clone();
    for (kind, name, value) in [
        ("int", "xbox-device-id", pad.to_string()),
        ("string", "xbox-target", target),
        (
            "bool",
            "button-inverted",
            crate::profile_xml::py_bool(inverted).to_owned(),
        ),
        ("string", "trigger-range", range.to_owned()),
    ] {
        node.children
            .push(Node::Element(property(kind, name, &value)));
    }
    node.children.extend(
        action
            .children
            .iter()
            .filter(|n| matches!(n, Node::Element(e) if is_label_or_mode(e)))
            .cloned(),
    );
    node
}

/// A pack just built, read back as `device_library._read_pack` does: `Err` is why it
/// can't be read (Python returns the wires' problem text as it is).
pub fn read_back(data: &[u8]) -> Result<DevicePack, String> {
    if let Some(problem) = crate::stores::read_pack_problem(data) {
        return Err(problem);
    }
    let pack = DevicePack::read_lenient(data).map_err(|e| e.to_string())?;
    if let Some(wires) = &pack.wires {
        let problem = crate::device_pack::wires_problem(wires);
        if !problem.is_empty() {
            return Err(problem);
        }
    }
    Ok(pack)
}

fn is_label_or_mode(property: &Element) -> bool {
    property.tag == "property"
        && matches!(
            property.child("name").and_then(Element::text).as_deref(),
            Some("action-label" | "activation-mode")
        )
}

/// Float, int and bool properties as Python writes them back (`str(float)`, `str(int)`,
/// `True`/`False`); a value Python could not have read stays as it is.
fn canonical_values(element: &mut Element) {
    if element.tag == "property" {
        let kind = element.attribute("type").map(str::to_owned);
        if let Some(Node::Element(value)) = element
            .children
            .iter_mut()
            .find(|n| matches!(n, Node::Element(e) if e.tag == "value"))
        {
            let text = value.text().unwrap_or_default();
            match kind.as_deref() {
                Some("float") => {
                    if let Some(v) = crate::profile_xml::parse_py_float(&text) {
                        value.set_float(v);
                    }
                }
                Some("int") => {
                    if let Some(v) = crate::pyfloat::python_int(&text) {
                        value.set_text(&v.to_string());
                    }
                }
                Some("bool") => {
                    if let Some(v) = bool_text(&text) {
                        value.set_bool(v);
                    }
                }
                _ => {}
            }
        }
        return;
    }
    for child in &mut element.children {
        if let Node::Element(e) = child {
            canonical_values(e);
        }
    }
}

/// An action as `AbstractActionData.to_xml` writes it, as far as it can be told from the
/// XML: Map to Xbox rebuilt; the id lists of a container in `get_actions()` order (Chain's
/// numbered from 0 in number order, Hat Buttons' by direction); the `action-label` then
/// `activation-mode` property written last, once each; and float, int and bool values in
/// Python's text.
pub fn normal_action(
    action: &Element,
    rules: Option<&ActionRules>,
    ctx: &WriteCtx<'_>,
) -> (Element, bool) {
    // The action's own write hook (registered by `gremlin_actions`) is Python's
    // `_from_xml` then `_to_xml`; a type without one is written as far as the XML tells.
    if let Some(rules) = rules {
        match rules.write(action, ctx) {
            Written::Node(node) => return (node, false),
            Written::Dropped => return (action.clone(), true),
            Written::Unknown => {}
        }
    }
    (generic_action(action), false)
}

/// What can be told from the XML alone (no write hook for the type).
fn generic_action(action: &Element) -> Element {
    let tag = action.attribute("type").unwrap_or("");
    let mut node = if tag == "map-to-xbox" {
        xbox_rebuilt(action)
    } else {
        action.clone()
    };
    if let Some(names) = container_names(tag) {
        reorder_slots(&mut node, |e| names.iter().position(|n| *n == e.tag));
    } else if tag == "chain" {
        let mut numbers: Vec<u64> = node
            .elements()
            .filter_map(|e| chain_number(&e.tag))
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        reorder_slots(&mut node, |e| {
            chain_number(&e.tag).and_then(|n| numbers.iter().position(|x| *x == n))
        });
        for child in &mut node.children {
            if let Node::Element(e) = child {
                if let Some(n) = chain_number(&e.tag) {
                    if let Some(at) = numbers.iter().position(|x| *x == n) {
                        e.tag = format!("chain-{at}");
                    }
                }
            }
        }
    } else if tag == "hat-buttons" {
        let known = hat_directions(&property_text(&node, "button-count").unwrap_or_default());
        let has_ids = |e: &Element| e.elements().any(|c| c.tag == "action-id");
        let mut extras: Vec<String> = Vec::new();
        for e in node.elements().filter(|e| has_ids(e)) {
            if !known.contains(&e.tag.as_str()) && !extras.contains(&e.tag) {
                extras.push(e.tag.clone());
            }
        }
        reorder_slots(&mut node, |e| {
            if !has_ids(e) {
                return None;
            }
            known.iter().position(|n| *n == e.tag).or_else(|| {
                extras
                    .iter()
                    .position(|n| *n == e.tag)
                    .map(|i| known.len() + i)
            })
        });
    }
    {
        // The label and the mode go last, once each (the first of each name).
        let mut tail: Vec<Node> = Vec::new();
        for want in ["action-label", "activation-mode"] {
            let at = node.children.iter().position(|n| {
                matches!(n, Node::Element(e) if is_label_or_mode(e)
                    && e.child("name").and_then(Element::text).as_deref() == Some(want))
            });
            if let Some(at) = at {
                tail.push(node.children[at].clone());
            }
        }
        node.children
            .retain(|n| !matches!(n, Node::Element(e) if is_label_or_mode(e)));
        node.children.extend(tail);
    }
    canonical_values(&mut node);
    node
}

/// A mode's collected wires while they are built.
struct Bucket {
    name: String,
    lines: Vec<String>,
    inputs: Vec<Element>,
}

/// A key's name as this PC's layout gives it ("Key 30" when it can't be told).
fn key_name(id: &str, env: &dyn WireEnv) -> String {
    let number: u32 = id.trim().parse().unwrap_or(0);
    let (scan, extended) = (number & 0xFFFF, number >> 16 != 0);
    env.key_layout()
        .and_then(|layout| {
            crate::keys::KeyTables::new()
                .key_from_code(layout, scan, extended)
                .ok()
        })
        .map_or_else(|| format!("Key {scan}"), |key| key.name().to_owned())
}

/// A mouse input by name ("Mouse Left").
fn mouse_name(id: &str) -> String {
    let word = match id.trim() {
        "1" => "Left",
        "2" => "Right",
        "3" => "Middle",
        "4" => "Forward",
        "5" => "Back",
        "10" => "Wheel Up",
        "11" => "Wheel Down",
        other => other,
    };
    format!("Mouse {word}")
}

/// The control as the pack file stores it; the import window names it (`describe::wire_lines`).
/// A key and a mouse input are named, never "Control N" (G11).
fn input_word(input: &Input, env: &dyn WireEnv) -> String {
    match input.input_type.as_str() {
        "axis" => format!("Axis {}", input.input_id),
        "hat" => format!("Hat {}", input.input_id),
        "button" => format!("Button {}", input.input_id),
        "key" => key_name(&input.input_id, env),
        "mouse" => mouse_name(&input.input_id),
        _ => format!("Control {}", input.input_id),
    }
}

/// The action elements below (and including) `root`, depth first, each once; ids in the
/// XML order. `seen` is shared by the walks that must see an action once.
fn walk<'a>(
    library: &'a HashMap<String, Element>,
    root: &'a Element,
    seen: &mut HashSet<String>,
    out: &mut Vec<&'a Element>,
) {
    let key = normalize_uuid(root.attribute("id").unwrap_or(""));
    if !seen.insert(key) {
        return;
    }
    out.push(root);
    for child in child_ids(root) {
        if let Some(found) = library.get(&normalize_uuid(&child)) {
            walk(library, found, seen, out);
        }
    }
}

/// `device_pack._mode_tree`: each mode's parent ("" at the top), for these modes and
/// their parents, in the order Python fills it.
fn mode_tree(model: &ProfileModel, names: &[String]) -> Map<String, Value> {
    let mut tree: Vec<(String, String)> = Vec::new();
    let mut pending: Vec<String> = names.to_vec();
    while let Some(name) = pending.pop() {
        if tree.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let parent = model
            .document()
            .modes
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.parent.clone())
            .unwrap_or_default();
        tree.push((name, parent.clone()));
        if !parent.is_empty() {
            pending.push(parent);
        }
    }
    tree.into_iter()
        .map(|(n, p)| (n, Value::String(p)))
        .collect()
}

/// `device_pack._with_logical_uids`: each Logical Device target with its permanent id.
fn with_logical_uids(action: &mut Element, env: &dyn WireEnv) {
    if action.attribute("type") != Some("map-to-logical-device") {
        return;
    }
    if property_text(action, "logical-input-uid").is_some() {
        return;
    }
    let kind = property_text(action, "logical-input-type")
        .map(|t| t.trim().to_lowercase())
        .filter(|t| crate::event::InputType::from_name(t).is_ok());
    let number = property_text(action, "logical-input-id").and_then(|t| t.trim().parse().ok());
    let uid = match (kind, number) {
        (Some(kind), Some(number)) => env.logical_uid_of(&kind, number),
        _ => None,
    };
    if let Some(uid) = uid.filter(|u| !u.is_empty()) {
        action
            .children
            .push(Node::Element(property("string", "logical-input-uid", &uid)));
    }
}

fn is_osc_block(node: &Element) -> bool {
    node.child("osc-uid").is_some()
        || node
            .child("device-id")
            .and_then(Element::text)
            .and_then(|t| guid_hex(&t))
            .as_deref()
            == Some(OSC_DEVICE)
}

/// `device_pack._with_osc_uids`: each OSC input block with its permanent id, and the OSC
/// rows they are on, with the rows any written action names (a Condition, a Macro step; the
/// `texts` are the actions' XML).
fn with_osc_uids(buckets: &mut [Bucket], texts: &[String], env: &dyn WireEnv) -> Vec<Value> {
    let mut wanted: Vec<String> = Vec::new();
    for bucket in buckets.iter_mut() {
        for block in bucket.inputs.iter_mut() {
            if !is_osc_block(block) {
                continue;
            }
            let kind = block
                .child("input-type")
                .and_then(Element::text)
                .map(|t| t.trim().to_lowercase())
                .filter(|t| crate::event::InputType::from_name(t).is_ok());
            let number: Option<i64> = block
                .child("input-id")
                .and_then(Element::text)
                .and_then(|t| t.trim().parse().ok());
            let (Some(mut kind), Some(mut number)) = (kind, number) else {
                continue;
            };
            let have = block
                .child("osc-uid")
                .and_then(Element::text)
                .map(|t| t.trim().to_lowercase())
                .filter(|t| !t.is_empty());
            let found = env.osc_resolve(have.as_deref(), &kind, number);
            let Some(uid) = found.uid else {
                continue;
            };
            if let Some((k, n)) = found.ident {
                kind = k;
                number = n;
            }
            set_osc_ref(block, &kind, number, &uid);
            if !wanted.contains(&uid) {
                wanted.push(uid);
            }
        }
    }
    for text in texts {
        for named in refs_of(text) {
            if let PackRef::Osc { uid, .. } = named {
                let uid = uid.trim().to_lowercase();
                if !uid.is_empty() && !wanted.contains(&uid) {
                    wanted.push(uid);
                }
            }
        }
    }
    let every = env.osc_rows();
    wanted
        .iter()
        .flat_map(|uid| {
            every
                .iter()
                .filter(move |row| row.get("uid").and_then(Value::as_str) == Some(uid.as_str()))
                .cloned()
        })
        .collect()
}

/// `device_pack._set_osc_ref`: type, number and `<osc-uid>` after `<input-id>`.
fn set_osc_ref(node: &mut Element, kind: &str, number: i64, uid: &str) {
    let mut id_at = None;
    for (i, child) in node.children.iter_mut().enumerate() {
        if let Node::Element(e) = child {
            match e.tag.as_str() {
                "input-type" => e.set_text(kind),
                "input-id" => {
                    e.set_text(&number.to_string());
                    id_at = Some(i);
                }
                "osc-uid" => {
                    e.set_text(uid);
                    return;
                }
                _ => {}
            }
        }
    }
    let at = id_at.map_or(node.children.len(), |i| i + 1);
    node.children
        .insert(at, Node::Element(Element::with_text("osc-uid", uid)));
}

/// What [`collect_wires_report`] makes: the wires, and what Export left out of them (said
/// after Export, D-XI-FIXES 8).
#[derive(Debug, Clone, PartialEq)]
pub struct Collected {
    pub wires: Value,
    pub left_out: Vec<String>,
}

/// "2 unfinished actions (A, B)": the sentence for something Export left out. At most five are
/// named.
fn left_out_text(items: &[String], one: &str, many: &str) -> String {
    let mut list = items
        .iter()
        .take(5)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > 5 {
        list.push_str(&format!(", and {} more", items.len() - 5));
    }
    let word = if items.len() == 1 { one } else { many };
    format!("{} {word} ({list})", items.len())
}

/// `device_pack._collect_wires`: what a device's bindings in a profile become in
/// `bindings/wires.json`: its modes (a line and an input block per bound input), the
/// actions they reach, the outputs they send to, the mode tree and the OSC rows. `only`:
/// the modes to take (None: all).
pub fn collect_wires(
    profile: &ProfileModel,
    guid: &str,
    only: Option<&[String]>,
    env: &dyn WireEnv,
) -> Value {
    collect_wires_report(profile, guid, only, env).wires
}

/// [`collect_wires`] with what was left out. An action whose write hook says no (unfinished) is
/// not written; an input none of whose actions is written is left out whole, so an import never
/// replaces a working wire with an empty one (D-XI-FIXES 8). The outputs, OSC rows and OSC
/// targets come from every action that is written, whatever its kind (08 S117-S120).
pub fn collect_wires_report(
    profile: &ProfileModel,
    guid: &str,
    only: Option<&[String]>,
    env: &dyn WireEnv,
) -> Collected {
    let empty = || Collected {
        wires: json!({"modes": [], "actions": [], "outputs": [], "tree": {}}),
        left_out: Vec::new(),
    };
    let text = guid.trim();
    if text.is_empty() {
        return empty();
    }
    let Some(want) = guid_hex(text) else {
        return empty();
    };
    // Each action as Python writes it; the walks below read these.
    let ids: HashSet<String> = profile
        .library()
        .iter()
        .map(|a| normalize_uuid(a.attribute("id").unwrap_or("")))
        .collect();
    let has_action = |id: &str| ids.contains(&normalize_uuid(id));
    let hook_env = HookEnv {
        env,
        keys: std::cell::RefCell::new(crate::keys::KeyTables::new()),
    };
    let write_ctx = WriteCtx {
        has_action: &has_action,
        env: &hook_env,
    };
    // Python walks every action object but writes only those whose `to_xml()` gives a node;
    // the others (unfinished, or failing to load) are left out and said.
    let mut dropped: HashSet<String> = HashSet::new();
    let library: HashMap<String, Element> = profile
        .library()
        .iter()
        .map(|a| {
            let id = normalize_uuid(a.attribute("id").unwrap_or(""));
            let (node, gone) = normal_action(a, profile.rules(), &write_ctx);
            if gone {
                dropped.insert(id.clone());
            }
            (id, node)
        })
        .collect();
    let id_of = |a: &Element| normalize_uuid(a.attribute("id").unwrap_or(""));
    let mut buckets: Vec<Bucket> = Vec::new();
    let mut actions: Vec<&Element> = Vec::new();
    let mut action_seen: HashSet<String> = HashSet::new();
    let mut unfinished: Vec<String> = Vec::new();
    let mut unfinished_seen: HashSet<String> = HashSet::new();
    let mut unwritten_inputs: Vec<String> = Vec::new();
    for input in profile.inputs() {
        if guid_hex(&input.device_id).as_deref() != Some(want.as_str()) {
            continue;
        }
        if input.bindings.is_empty() {
            continue;
        }
        let mode = if input.mode.is_empty() {
            "Default".to_owned()
        } else {
            input.mode.clone()
        };
        if only.is_some_and(|m| !m.contains(&mode)) {
            continue;
        }
        // Every action the input reaches, each once, in the order Python walks them.
        let mut reached: Vec<&Element> = Vec::new();
        let mut shared: HashSet<String> = HashSet::new();
        for binding in &input.bindings {
            let Some(root) = library.get(&normalize_uuid(&binding.root_action)) else {
                continue;
            };
            walk(&library, root, &mut shared, &mut reached);
        }
        let control = input_word(input, env);
        let place = if mode == "Default" {
            String::new()
        } else {
            format!(" in {mode}")
        };
        let real: Vec<&Element> = reached
            .iter()
            .copied()
            .filter(|a| a.attribute("type") != Some("root"))
            .collect();
        for action in real.iter().copied().filter(|a| dropped.contains(&id_of(a))) {
            if unfinished_seen.insert(id_of(action)) {
                let tag = action.attribute("type").unwrap_or("");
                let name = profile.rules().and_then(|r| r.name_of(tag)).unwrap_or(tag);
                unfinished.push(format!("{name} on {control}{place}"));
            }
        }
        if !real.is_empty() && real.iter().all(|a| dropped.contains(&id_of(a))) {
            unwritten_inputs.push(format!("{control}{place}"));
            continue;
        }
        // The fallback line: where the written actions send to (the importing PC works its
        // own sentence out from the actions, 08 S120).
        let labels: Vec<String> = reached
            .iter()
            .copied()
            .filter(|a| !dropped.contains(&id_of(a)))
            .filter_map(|action| match action.attribute("type") {
                Some("map-to-vjoy") => vjoy_label(action, env),
                Some("map-to-xbox") => xbox_label(action),
                _ => None,
            })
            .collect();
        let dest = labels.join(" + ");
        let line = if dest.is_empty() {
            control
        } else {
            format!("{control} \u{2192} {dest}")
        };
        let at = match buckets.iter().position(|b| b.name == mode) {
            Some(at) => at,
            None => {
                buckets.push(Bucket {
                    name: mode.clone(),
                    lines: Vec::new(),
                    inputs: Vec::new(),
                });
                buckets.len() - 1
            }
        };
        buckets[at].lines.push(line);
        buckets[at].inputs.push(input_element(input));
        for action in reached {
            if action_seen.insert(id_of(action)) {
                actions.push(action);
            }
        }
    }
    let mut action_blocks: Vec<Element> = actions
        .iter()
        .copied()
        .filter(|a| !dropped.contains(&id_of(a)))
        .cloned()
        .collect();
    let texts: Vec<String> = action_blocks.iter().map(et_tostring).collect();
    // The outputs: every vJoy and pad any written action names, in the order they come.
    let mut outputs: Vec<String> = Vec::new();
    for text in &texts {
        for named in refs_of(text) {
            let title = match named {
                PackRef::Vjoy(n) => format!("vJoy {n}"),
                PackRef::Xbox(n) => format!("Xbox {n}"),
                _ => continue,
            };
            if !outputs.contains(&title) {
                outputs.push(title);
            }
        }
    }
    // The Send OSC targets they aim at, as OSC's file has them.
    let mut osc_targets: Vec<Value> = Vec::new();
    let mut lost_targets: Vec<String> = Vec::new();
    let mut target_seen: HashSet<String> = HashSet::new();
    for text in &texts {
        for named in refs_of(text) {
            let PackRef::OscTarget { id, name } = named else {
                continue;
            };
            if id.is_empty() || !target_seen.insert(id.clone()) {
                continue;
            }
            match env.osc_target(&id) {
                Some(t) => osc_targets
                    .push(json!({"id": t.id, "name": t.name, "host": t.host, "port": t.port})),
                None => lost_targets.push(if name.is_empty() { id } else { name }),
            }
        }
    }
    for action in &mut action_blocks {
        with_logical_uids(action, env);
    }
    let names: Vec<String> = buckets.iter().map(|b| b.name.clone()).collect();
    let osc = with_osc_uids(&mut buckets, &texts, env);
    let modes: Vec<Value> = buckets
        .iter()
        .map(|b| {
            json!({
                "name": b.name,
                "lines": b.lines,
                "inputs": b.inputs.iter().map(et_tostring).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut out = Map::new();
    out.insert("modes".into(), Value::Array(modes));
    out.insert(
        "actions".into(),
        Value::Array(
            action_blocks
                .iter()
                .map(|a| Value::String(et_tostring(a)))
                .collect(),
        ),
    );
    out.insert("outputs".into(), json!(outputs));
    out.insert("tree".into(), Value::Object(mode_tree(profile, &names)));
    if !osc.is_empty() {
        out.insert("osc".into(), Value::Array(osc));
    }
    if !osc_targets.is_empty() {
        out.insert("oscTargets".into(), Value::Array(osc_targets));
    }
    let mut left_out = Vec::new();
    if !unfinished.is_empty() {
        left_out.push(left_out_text(
            &unfinished,
            "unfinished action",
            "unfinished actions",
        ));
    }
    if !unwritten_inputs.is_empty() {
        left_out.push(left_out_text(
            &unwritten_inputs,
            "control with no finished action",
            "controls with no finished action",
        ));
    }
    if !lost_targets.is_empty() {
        left_out.push(left_out_text(
            &lost_targets,
            "Send OSC target that OSC doesn't have",
            "Send OSC targets that OSC doesn't have",
        ));
    }
    Collected {
        wires: Value::Object(out),
        left_out,
    }
}

// ---- build_gmap ---------------------------------------------------------------------

/// `build_gmap`'s options.
#[derive(Debug, Clone, Copy, Default)]
pub struct GmapOptions<'a> {
    /// A damaged module file goes in as it is, its reason in `gmap.json["damaged"]`.
    pub keep_damaged: bool,
    /// A stick with no module file: no folder part, only its bindings.
    pub no_file_ok: bool,
    pub made_by: &'a str,
    pub note: &'a str,
    /// The modes whose wires go in (None: every mode).
    pub modes: Option<&'a [String]>,
}

/// An output module the wires send to: the title it is shown by, the name it was looked up
/// by, and the module.
type OutputEntry = (String, String, OutputModule);

/// `device_zip._bindings`: the bindings part of the wires and the output modules they
/// send to.
fn bindings(wires: &Value, env: &dyn GmapEnv) -> (Option<Value>, Vec<OutputEntry>) {
    if !truthy(wires.get("modes")) {
        return (None, Vec::new());
    }
    let mut part = Map::new();
    part.insert("modes".into(), wires["modes"].clone());
    part.insert(
        "actions".into(),
        wires.get("actions").cloned().unwrap_or(Value::Null),
    );
    part.insert(
        "tree".into(),
        wires.get("tree").cloned().unwrap_or(Value::Null),
    );
    for key in ["osc", "oscTargets"] {
        if truthy(wires.get(key)) {
            part.insert(key.into(), wires[key].clone());
        }
    }
    let mut outputs = Vec::new();
    for name in wires
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = str_of(Some(name));
        if let Some(found) = output_module_of(&name, env) {
            outputs.push(found);
        }
    }
    (Some(Value::Object(part)), outputs)
}

/// The output module for "vJoy N" or a pad: by its title, and for a vJoy also by the name of
/// the module that really drives that vJoy (A2-5). Not found, or empty: None.
fn output_module_of(title: &str, env: &dyn GmapEnv) -> Option<OutputEntry> {
    let number = title
        .strip_prefix("vJoy ")
        .and_then(|n| n.trim().parse::<i64>().ok());
    let mut tries = vec![title.to_owned()];
    if let Some(n) = number {
        let own = env.vjoy_module_name(n);
        if !own.is_empty() && own != title {
            tries.push(own);
        }
    }
    tries.into_iter().find_map(|name| {
        let module = env.output_module(&name)?;
        truthy(Some(&module.doc)).then(|| (title.to_owned(), name, module))
    })
}

/// [`carry_pictures`]' answer: the document, the files to pack, the names not read.
type Carried = (Value, Vec<(String, Vec<u8>)>, Vec<String>);

/// A module document with every picture it names as `pictures/<file>`, the picture files to
/// pack, and what could not be read (D-XI-FIXES 9). `fetch(normal, stored)`: the bytes of a
/// picture; `normal` is its `pictures/<file>` name ("" for one outside the folder), `stored`
/// the reference as the document has it.
fn carry_pictures(
    doc: &Value,
    makes_photo: &dyn Fn(&Value) -> bool,
    fetch: &dyn Fn(&str, &str) -> Option<Vec<u8>>,
) -> Carried {
    let stored = named_refs_with(doc, makes_photo);
    let mut mapping: HashMap<String, String> = HashMap::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let photo = picture_ref(DEVICE_PHOTO);
    // The pictures in the device's own folder keep their names.
    for reference in &stored {
        let normal = normal_ref(reference);
        let file = picture_name(&normal);
        if file.is_empty() {
            continue;
        }
        mapping.insert(reference.clone(), normal.clone());
        if files.iter().any(|(f, _)| *f == file) {
            continue;
        }
        match fetch(&normal, reference) {
            Some(bytes) => files.push((file, bytes)),
            // The made device photo may not exist yet: not a loss.
            None if normal != photo => unread.push(file),
            None => {}
        }
    }
    // The ones outside it are copied in under a free name.
    for reference in &stored {
        let normal = normal_ref(reference);
        if !picture_name(&normal).is_empty() || normal.is_empty() {
            continue;
        }
        let base = outside_name(reference);
        match fetch("", reference) {
            Some(bytes) => {
                let file = free_picture_name(&base, &files);
                mapping.insert(reference.clone(), format!("{PICTURES}{file}"));
                files.push((file, bytes));
            }
            None => unread.push(base),
        }
    }
    unread.sort();
    unread.dedup();
    (replace_strings(doc, &mapping), files, unread)
}

/// The file name an outside picture reference ends in ("a.png" for `C:\x\a.png` and for
/// `file:///C:/x/a.png`), a plain name safe to write.
fn outside_name(reference: &str) -> String {
    let local = crate::module_pictures::local_path(reference);
    let name = local
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| last_name(reference));
    safe_picture_file(&name)
}

/// A file name for a picture in a pack: no folder parts, and not a name Windows reserves for a
/// device (a name like "NUL.png" gets a "_" before it).
pub(crate) fn safe_picture_file(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let plain = plain.trim_matches([' ', '.']).to_owned();
    let plain = if plain.is_empty() {
        "picture".to_owned()
    } else {
        plain
    };
    if crate::stores::is_reserved_file_name(&plain) {
        format!("_{plain}")
    } else {
        plain
    }
}

/// `name`, or "name (2).ext" and so on, not yet one of `files` (compared as Windows does).
fn free_picture_name(name: &str, files: &[(String, Vec<u8>)]) -> String {
    let taken = |n: &str| files.iter().any(|(f, _)| f.eq_ignore_ascii_case(n));
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_owned())
}

/// "2 images could not be read and are not in the file (a.png, b.png)".
fn unread_text(files: &[String]) -> String {
    left_out_text(
        files,
        "image that couldn't be read, so it isn't in the file",
        "images that couldn't be read, so they aren't in the file",
    )
}

/// Why a module file Export reads can't be exported: "" when it can. A file that is only open
/// in another program is not called damaged (G14).
fn module_unreadable_text(env: &dyn GmapEnv, name: &str, guid: &str, damaged: &str) -> String {
    if module_busy_now(damaged) {
        format!(
            "The module file of {} can't be read right now: another program may have it \
             open. Try again in a moment.",
            env.folder_name(name, guid)
        )
    } else {
        format!(
            "The module file of {} is damaged and can't be read, so it can't be exported. To go on, \
             choose Start Fresh on the device's card. The program keeps the damaged file.",
            env.folder_name(name, guid)
        )
    }
}

/// The reason a module file can't be read (`store.damage_of`) comes from the disk, not from
/// what the file holds: it is locked or not allowed right now.
pub fn module_busy_now(reason: &str) -> bool {
    reason.starts_with("it can't be read ([Errno")
        || reason.starts_with("it can't be read ([WinError")
}

/// `device_zip.build_gmap` as the entries of the zip, in Python's order (pictures sorted).
/// An `Err` says why it can't be made.
pub fn gmap_members(
    env: &dyn GmapEnv,
    device_name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<Members, String> {
    gmap_members_report(env, device_name, guid, wires, opts).map(|(members, _)| members)
}

/// [`gmap_members`] with what was left out: the pictures that could not be read.
pub fn gmap_members_report(
    env: &dyn GmapEnv,
    device_name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<(Members, Vec<String>), String> {
    let name = clean(device_name);
    let guid = guid.trim();
    if name.is_empty() {
        return Err("Choose a device.".into());
    }
    let module = env.module_source(&name, guid);
    let has_file = module.is_some();
    if !has_file && !opts.no_file_ok {
        return Err(NO_FILE.into());
    }
    let damaged = module
        .as_ref()
        .map(|m| m.damaged.clone())
        .unwrap_or_default();
    if !damaged.is_empty() && !opts.keep_damaged {
        return Err(module_unreadable_text(env, &name, guid, &damaged));
    }
    let mut label = Map::new();
    label.insert("format".into(), json!(GMAP_FORMAT));
    label.insert("version".into(), json!(GMAP_VERSION));
    label.insert("device".into(), json!(env.shown_name_of(&name, guid)));
    label.insert("deviceName".into(), json!(name));
    label.insert("id".into(), json!(env.id_key(&name, guid)));
    label.insert("direction".into(), json!(env.direction_for(&name, guid)));
    label.insert("exportedAt".into(), json!(env.now_iso()));
    label.insert("app".into(), json!(env.code_version()));
    label.insert(
        "parts".into(),
        if has_file {
            json!(["folder"])
        } else {
            json!([])
        },
    );
    label.insert("madeBy".into(), json!(clean(opts.made_by)));
    label.insert("note".into(), json!(opts.note.trim()));
    label.insert("modes".into(), json!([]));
    let mut part = None;
    let mut outputs: Vec<OutputEntry> = Vec::new();
    if let Some(wires) = wires {
        if let Some(parts) = label.get_mut("parts").and_then(Value::as_array_mut) {
            parts.push(json!("bindings"));
        }
        let (p, o) = bindings(&only_modes(wires, opts.modes), env);
        if let Some(p) = &p {
            let names: Vec<String> = p["modes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(mode_name)
                .collect();
            label.insert("modes".into(), json!(names));
        }
        part = p;
        outputs = o;
    }
    // The sounds the actions play go into the file and the actions name them there (08 S136).
    let (sounds, lost_sounds) = match part.as_mut() {
        Some(part) => carry_sounds(part, env),
        None => (Vec::new(), Vec::new()),
    };
    let mut members: Members = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    match module {
        None => members.push((GMAP_JSON.into(), entry_json(&Value::Object(label)))),
        Some(module) if !damaged.is_empty() => {
            label.insert("damaged".into(), json!(damaged));
            members.push((GMAP_JSON.into(), entry_json(&Value::Object(label))));
            members.push((MODULE_JSON.into(), module.bytes));
        }
        Some(module) => {
            let fetch = |normal: &str, stored: &str| {
                let inside = (!normal.is_empty())
                    .then(|| env.picture(&name, guid, normal))
                    .flatten();
                inside.or_else(|| env.source_picture(&name, guid, stored))
            };
            let (doc, pictures, lost) =
                carry_pictures(&module.doc, &|d| env.makes_device_photo(d), &fetch);
            unread.extend(lost);
            let mut doc = doc.as_object().cloned().unwrap_or_default();
            doc.shift_remove("boundGuidLocal");
            doc.shift_remove("boundName");
            members.push((GMAP_JSON.into(), entry_json(&Value::Object(label))));
            members.push((MODULE_JSON.into(), entry_json(&Value::Object(doc))));
            let mut pictures = pictures;
            pictures.sort_by(|a, b| a.0.cmp(&b.0));
            for (file, bytes) in pictures {
                members.push((format!("{PICTURES}{file}"), bytes));
            }
        }
    }
    if let Some(part) = part {
        members.push((WIRES_ENTRY.into(), entry_json(&part)));
    }
    for (file, bytes) in sounds {
        members.push((format!("{SOUNDS}/{file}"), bytes));
    }
    for (title, looked_up, module) in outputs {
        let fetch = |normal: &str, stored: &str| {
            let inside = (!normal.is_empty())
                .then(|| env.output_picture(&looked_up, normal))
                .flatten();
            inside.or_else(|| env.source_picture(&looked_up, "", stored))
        };
        let (doc, pictures, lost) =
            carry_pictures(&module.doc, &|d| env.makes_device_photo(d), &fetch);
        unread.extend(lost);
        let mut doc = doc.as_object().cloned().unwrap_or_default();
        doc.shift_remove("boundGuidLocal");
        doc.shift_remove("boundName");
        doc.insert("device".into(), json!(title));
        if env.is_output_name(&title) {
            doc.insert("direction".into(), json!("dest"));
        }
        doc.insert(
            "pack".into(),
            json!({"exportedName": title, "exportedGuid": module.guid, "slug": module.slug}),
        );
        let slug = module.slug;
        members.push((
            format!("{OUTPUTS}{slug}.json"),
            entry_json(&Value::Object(doc)),
        ));
        let mut pictures = pictures;
        pictures.sort_by(|a, b| a.0.cmp(&b.0));
        for (file, bytes) in pictures {
            members.push((format!("{OUTPUTS}{slug}/{PICTURES}{file}"), bytes));
        }
    }
    unread.sort();
    unread.dedup();
    let mut left_out = Vec::new();
    if !unread.is_empty() {
        left_out.push(unread_text(&unread));
    }
    if !lost_sounds.is_empty() {
        left_out.push(left_out_text(
            &lost_sounds,
            "sound that couldn't be read, so it isn't in the file",
            "sounds that couldn't be read, so they aren't in the file",
        ));
    }
    Ok((members, left_out))
}

/// Every sound the actions of the bindings play, as the files to pack (`sounds/<file>`) and the
/// names of those that couldn't be read. The actions are rewritten to name each packed sound
/// as `<device>\sounds\<file>`; an unread sound stays as it is. The same sound twice is
/// packed once; two different sounds with one file name get a free name (08 S136).
fn carry_sounds(part: &mut Value, env: &dyn GmapEnv) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let Some(blocks) = part.get_mut("actions").and_then(Value::as_array_mut) else {
        return (Vec::new(), Vec::new());
    };
    let mut stored: Vec<String> = Vec::new();
    for block in blocks.iter().filter_map(Value::as_str) {
        for named in refs_of(block) {
            if let PackRef::Sound(path) = named {
                if !stored.contains(&path) {
                    stored.push(path);
                }
            }
        }
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut moved = std::collections::BTreeMap::new();
    for path in stored {
        let name = sound_member_name(&path);
        let Some(bytes) = env.sound(&path) else {
            unread.push(name);
            continue;
        };
        let file = free_sound_member(&name, &bytes, &files);
        if !files.iter().any(|(f, _)| f.eq_ignore_ascii_case(&file)) {
            files.push((file.clone(), bytes));
        }
        let packed = Kept {
            device: String::new(),
            file,
        };
        moved.insert(path, packed.path());
    }
    if !moved.is_empty() {
        let moves = RefMoves {
            files: FileMoves {
                sounds: moved,
                ..FileMoves::default()
            },
            ..RefMoves::default()
        };
        for block in blocks.iter_mut() {
            if let Value::String(text) = block {
                *text = rewrite(text, &moves);
            }
        }
    }
    unread.sort();
    unread.dedup();
    (files, unread)
}

/// The plain file name a sound is packed under: its own, with no folder.
fn sound_member_name(stored: &str) -> String {
    let name = match kept(stored) {
        Some(sound) => sound.file,
        None => stored
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default()
            .to_owned(),
    };
    safe_picture_file(&name)
}

/// `name` when no packed sound has it, or the one that has it is the same sound; else
/// "name (2).ext", "name (3).ext" and so on.
fn free_sound_member(name: &str, bytes: &[u8], files: &[(String, Vec<u8>)]) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut file = name.to_owned();
    let mut number = 2;
    loop {
        match files.iter().find(|(f, _)| f.eq_ignore_ascii_case(&file)) {
            Some((_, held)) if held != bytes => {
                file = format!("{stem} ({number}){ext}");
                number += 1;
            }
            _ => return file,
        }
    }
}

/// `device_zip.build_gmap`: the `.gmap` bytes, or why it can't be made.
pub fn build_gmap(
    env: &dyn GmapEnv,
    device_name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<Vec<u8>, String> {
    let members = gmap_members(env, device_name, guid, wires, opts)?;
    crate::stores::PackMembers { members }
        .write()
        .map_err(|e| e.to_string())
}

// ---- the library's _build -----------------------------------------------------------

/// What `device_library._build` returns beside the bytes (`info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Built {
    pub data: Vec<u8>,
    /// A damaged module file kept as it is: (entry, bytes).
    pub damaged: Option<(String, Vec<u8>)>,
    /// The module file kept exactly in `exact/`: (entry, bytes).
    pub exact: Option<(String, Vec<u8>)>,
}

/// `device_library._build`: the saved setup of a device: the `.gmap` Export makes with
/// its wires in every mode of `wires` (None: no bindings). A stick with no module file
/// gets a `.gmap` of its bindings only. `keep_damaged` (autosaves): a damaged module file
/// goes in as it is, and the whole folder goes in under `exact/` (S18).
pub fn build_setup(
    env: &dyn GmapEnv,
    name: &str,
    guid: &str,
    wires: Option<&Value>,
    keep_damaged: bool,
) -> Result<Built, String> {
    let module = env.module_source(name, guid);
    let opts = GmapOptions {
        keep_damaged,
        no_file_ok: true,
        ..GmapOptions::default()
    };
    let members = gmap_members(env, name, guid, wires, &opts)?;
    let data = crate::stores::PackMembers { members }
        .write()
        .map_err(|e| e.to_string())?;
    let mut built = Built {
        data,
        ..Built::default()
    };
    let damaged = module.as_ref().is_some_and(|m| !m.damaged.is_empty());
    if let (true, Some(module)) = (damaged, &module) {
        built.damaged = Some((MODULE_JSON.to_owned(), module.bytes.clone()));
    }
    if keep_damaged && module.is_some() {
        let mut files = env.folder_files(name, guid)?;
        files.sort_by_key(|(path, _)| {
            path.split('/')
                .map(str::to_lowercase)
                .collect::<Vec<String>>()
        });
        let (data, exact) = with_folder(&built.data, &files)?;
        built.data = data;
        if !damaged {
            built.exact = exact;
        }
    }
    Ok(built)
}

// ---- _contents ----------------------------------------------------------------------

/// `device_library._contents`: what a pack holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    /// The parts it holds, in [`HOLDS`] order.
    pub holds: Vec<String>,
    pub modes: Vec<String>,
    /// Inputs with bindings (one per wire line).
    pub actions: i64,
    /// Inputs per vJoy.
    pub vjoys: Map<String, Value>,
}

/// `_contents(pack)` for a pack read by [`DevicePack::read`] (`_gmap_parts` gives the
/// module document, with a damaged file as `{}` and a "damaged" part).
pub fn contents(pack: &DevicePack) -> Contents {
    let doc = match (&pack.module, pack.gmap.get("damaged")) {
        (Some(m), damaged) if !truthy(damaged) => m.clone(),
        _ => json!({}),
    };
    let mut held: HashSet<&str> = HashSet::new();
    if truthy(doc.get("claim")) || truthy(doc.get("layout")) || !device_image_ref(&doc).is_empty() {
        held.insert("setup");
    }
    if truthy(doc.get("nodes")) || !device_photo_ref(&doc).is_empty() {
        held.insert("device_map");
    }
    if truthy(doc.get("view")) {
        held.insert("appearance");
    }
    if truthy(doc.get("calibration")) {
        held.insert("calibration");
    }
    // A damaged module file is a "damaged" object in the map (gmap.json's string
    // becomes {"file": "module.json", "reason": ...}).
    if truthy(pack.gmap.get("damaged")) {
        held.insert(DAMAGED_PART);
    }
    let mut modes = Vec::new();
    let mut actions = 0;
    let mut vjoys = Map::new();
    let wires = pack.wires.as_ref().and_then(Value::as_object);
    for mode in wires
        .and_then(|w| w.get("modes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !mode.is_object() {
            continue;
        }
        modes.push(if truthy(mode.get("name")) {
            str_of(mode.get("name"))
        } else {
            "Default".to_owned()
        });
        for line in mode
            .get("lines")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            actions += 1;
            let text = str_of(Some(line));
            let Some((_, dest)) = text.split_once('→') else {
                continue;
            };
            for label in dest.split(" + ") {
                let words: Vec<&str> = label.split_whitespace().collect();
                if words.len() >= 2
                    && words[0].to_lowercase() == "vjoy"
                    && !words[1].is_empty()
                    && words[1].chars().all(|c| c.is_ascii_digit())
                {
                    let n = vjoys.get(words[1]).and_then(Value::as_i64).unwrap_or(0) + 1;
                    vjoys.insert(words[1].to_owned(), json!(n));
                }
            }
        }
    }
    if !modes.is_empty() {
        held.insert("bindings");
    }
    Contents {
        holds: HOLDS
            .iter()
            .filter(|p| held.contains(*p))
            .map(|p| (*p).to_owned())
            .collect(),
        modes,
        actions,
        vjoys,
    }
}

// ---- _keep, first half ----------------------------------------------------------------

/// `_keep`'s keyword arguments the first half uses.
#[derive(Debug, Clone, Copy)]
pub struct KeepRequest<'a> {
    /// "user" or "autosave".
    pub origin: &'a str,
    pub own: bool,
    pub reason: &'a str,
    /// The parts to keep (None: all of [`PARTS`]).
    pub parts: Option<&'a [String]>,
    /// The setup's name (empty: the profile's, the reason's or the device's).
    pub name: &'a str,
    pub keep_damaged: bool,
}

/// The first half of `device_library._keep`: one built and read-back `.gmap` per profile
/// (the module only when `profiles` is empty), as the drafts [`Library::keep_setups`]
/// writes. `device_name` is the device's own name (`Library::own_name`). Nothing has been
/// written when this returns, so an `Err` needs no clean-up.
///
/// [`Library::keep_setups`]: crate::library::Library::keep_setups
pub fn keep_drafts(
    env: &dyn GmapEnv,
    profiles: &dyn ProfilePort,
    device_name: &str,
    guid: &str,
    paths: &[String],
    req: &KeepRequest<'_>,
) -> Result<Vec<SetupDraft>, String> {
    if device_name.is_empty() {
        return Err("Choose a device.".into());
    }
    let wanted: Vec<String> = PARTS
        .iter()
        .filter(|p| req.parts.is_none_or(|w| w.iter().any(|x| x == *p)))
        .map(|p| (*p).to_owned())
        .collect();
    let sources: Vec<Option<&String>> = if paths.is_empty() {
        vec![None]
    } else {
        paths.iter().map(Some).collect()
    };
    let mut drafts = Vec::new();
    for source in sources {
        let mut wires: Option<Value> = None;
        if let Some(path) = source {
            let mut read = |model: &ProfileModel| {
                wires = Some(collect_wires(model, guid, None, env));
            };
            profiles.read(path, &mut read)?;
        }
        let built = build_setup(env, device_name, guid, wires.as_ref(), req.keep_damaged)?;
        let pack = read_back(&built.data)?;
        let found = contents(&pack);
        let holds: Vec<String> = found
            .holds
            .iter()
            .filter(|p| {
                wanted.contains(p)
                    || (p.as_str() == DAMAGED_PART && wanted.iter().any(|w| w == "setup"))
            })
            .cloned()
            .collect();
        let profile_name = match source {
            Some(path) if !path.is_empty() && path != "." => std::path::Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Open profile".to_owned()),
            Some(_) => "Open profile".to_owned(),
            None => String::new(),
        };
        let title = [
            req.name,
            if req.origin == "autosave" {
                req.reason
            } else {
                ""
            },
            &profile_name,
            device_name,
        ]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or_default()
        .to_owned();
        let entry = built.damaged.as_ref().or(built.exact.as_ref());
        let profiles_json = match source {
            Some(path) => vec![json!({
                "name": profile_name,
                "path": if path.is_empty() { "." } else { path.as_str() },
                "modes": found.modes,
                "actions": found.actions,
            })],
            None => Vec::new(),
        };
        let autosave = req.origin == "autosave";
        drafts.push(SetupDraft {
            name: title,
            origin: req.origin.to_owned(),
            own: req.own,
            reason: req.reason.to_owned(),
            holds,
            profiles: profiles_json,
            vjoys: found.vjoys,
            covers: autosave.then(|| wanted.clone()),
            module_file: if !autosave {
                String::new()
            } else if built.damaged.is_some() {
                "damaged".to_owned()
            } else {
                entry
                    .map(|(e, _)| e.rsplit('/').next().unwrap_or(e).to_owned())
                    .unwrap_or_default()
            },
            entry: entry.cloned(),
            pack: built.data,
        });
    }
    Ok(drafts)
}

/// `library.current_pack` after its device checks: the device's current settings as a pack
/// in memory (a damaged module file goes in as it is, S20a). `own_name` is the device's
/// own name, `profile` the profile whose bindings go in (None: none).
pub fn current_pack(
    env: &dyn GmapEnv,
    own_name: &str,
    guid: &str,
    profile: Option<&ProfileModel>,
) -> Result<CurrentPack, String> {
    let wires = profile.map(|p| collect_wires(p, guid, None, env));
    let built = build_setup(env, own_name, guid, wires.as_ref(), true)?;
    let pack = read_back(&built.data)?;
    let found = contents(&pack);
    Ok(CurrentPack {
        data: built.data,
        holds: found.holds,
        modes: found.modes,
    })
}

pub mod template;

#[cfg(test)]
mod share_sounds_tests;
#[cfg(test)]
mod template_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod xi_fix_x3_tests;
