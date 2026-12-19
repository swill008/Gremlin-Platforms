// SPDX-License-Identifier: GPL-3.0-only

//! Device Pack import (`gremlin/device_pack.py`, the import side; 08 S72-S79, S106;
//! 10 S23-S24, S35, S60-S64). No UI.
//!
//! Ported here, function for function: `_read_zip` ([`read_zip`]), `pack_item_ids`
//! ([`item_ids`]), `_plan_wires` ([`PackImport::plan_wires`]), `_device_limits`
//! ([`device_limits`]), `_merge_module`, `_write_pictures`, `_apply_wires` and
//! `apply_zip` ([`PackImport::apply_zip`]). [`PackImport`] implements
//! [`PackPort`](crate::library_copy::PackPort), the port Copy to Another Stick and
//! Restore use.
//!
//! What is not in Rust yet is behind two small traits the app implements (tests fake
//! them), as `library_copy` does:
//!
//! - [`PackStore`]: the module store (`gremlin.modules.store`: device folders, damage
//!   checks, the History-recording writes, known and live devices).
//! - [`PackWorld`]: the Logical Device's and OSC's own files (`LogicalDevice`,
//!   `osc_persist`), which an import can add inputs to. [`NoWorld`] has neither.
//!
//! Differences from Python are listed on page 14 and in the doc of the function.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::event::InputType;
use crate::file_refs::Places;
use crate::library_copy::{
    output_uses, ApplyAnswer, Choices, MissingLogical, Onto, PackIds, PackPort, WirePlan,
};
use crate::library_made::{Made, TakenBack};
use crate::modules::{
    guid_key, is_gremlin_xbox_name, is_output_name, xbox_pad_of, Curve, UUID_OSC,
};
use crate::pack_refs::{refs_of, rewrite, FileMoves, PackRef, RefMoves};
use crate::profile_model::actions::{et_tostring, reachable};
use crate::profile_model::{
    normalize_uuid, random_uuid, Controls, InputKey, InputSnapshot, ProfileModel,
};
use crate::profile_xml::{parse_element, Element, Input, Node};
use crate::references::{axis_name_in, control_word};
use crate::stores::{pack_safe_member, DevicePack, PackMembers};

/// The pack format this program writes and reads (`PACK_FORMAT`). A newer pack is refused.
pub const PACK_FORMAT: i64 = 2;
const PICTURES: &str = "pictures";
const IMPORTED: &str = "imported";
const DEVICE_IMAGE_KEY: &str = "deviceImage";
const DEVICE_PHOTO: &str = "device-photo.png";
const LAYOUT_KEY: &str = "layout";
const LOGICAL_KEY: &str = "logical-device";
const OSC_KEYS: [&str; 4] = ["inputs", "server", "targets", "feedback"];
const OSC_NAME: &str = "osc:";
const KEY_NAME: &str = "key:";
pub(crate) const MAP_VIEW_KEYS: [&str; 10] = [
    "gridOn",
    "snapOn",
    "snapEntOn",
    "gridSize",
    "viewPct",
    "panX",
    "panY",
    "guidesX",
    "guidesY",
    "guidesOn",
];
const PRINT_KEYS: [&str; 2] = ["printArea", "print"];
const VIEW_WORDS: [&str; 17] = [
    "layout",
    "showPads",
    "showHats",
    "showMeters",
    "meterStyle",
    "meterWidth",
    "buttonStyle",
    "buttonSize",
    "buttonColumns",
    "buttonWidth",
    "colorLive",
    "colorMeter",
    "colorPress",
    "padAX",
    "padAY",
    "padBX",
    "padBY",
];
const INPUT_KEYS: [&str; 11] = [
    "in.checks",
    "in.names",
    "in.calibration",
    "in.view",
    "in.groups",
    "in.layout",
    "in.mapview",
    "in.print",
    "in.logical",
    "in.osc",
    "in.image",
];
const PICTURE_EXT: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".bmp"];

type Doc = Map<String, Value>;
/// A file an import wrote: its path and what it held before (None: it was new).
pub type Written = (PathBuf, Option<Vec<u8>>);

// ---- the ports --------------------------------------------------------------------

/// A device `store.match_known_device` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDevice {
    pub name: String,
    pub guid: String,
    pub connected: bool,
}

/// A connected stick or vJoy device, as `store.live_devices` lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveDevice {
    pub guid: String,
    pub button_count: i64,
    pub hat_count: i64,
    pub axis_count: i64,
    /// `axis_map[i].axis_index`, in order.
    pub axis_indices: Vec<i64>,
    pub is_virtual: bool,
    pub vjoy_id: i64,
}

/// The module store an import writes through (`gremlin.modules.store`). Writes record
/// History in the app; files are plain files, so reads go straight to the disk.
pub trait PackStore {
    /// `store.match_known_device(name, guid)`.
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice>;
    /// `store.live_devices()`.
    fn live_devices(&self) -> Vec<LiveDevice>;
    /// The controls of a device that isn't plugged in, when its whole list is known (03 S151,
    /// S150: the owner's `complete` list). None: plugged in, not set up here, or only the
    /// ticked controls are known (then no "doesn't have these controls" note).
    fn unplugged_limits(&self, guid: &str) -> Option<Controls>;
    /// `store.module_file(name, guid)`: the device's module file (may not exist yet).
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.ensure_device_dir(name, guid)`: the folder, made now.
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf>;
    /// `store.damage_of(path)`: why the file is damaged ("" when it isn't).
    fn damage_of(&self, path: &Path) -> String;
    /// `store.replace(path, data, who, force=force)`; a damaged module file is an `Err`.
    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()>;
    /// `store.delete_path(path, who)`.
    fn delete_path(&self, path: &Path) -> io::Result<()>;
    /// `store.put_picture_at(dest, data)`: atomic.
    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()>;
    /// `store.archive_stamp()`: "2026-12-14_hh_mm_ss" (year-month-day) style, local time.
    fn archive_stamp(&self) -> String;
    /// `store.folder_name_for(shown)`.
    fn folder_name_for(&self, shown: &str) -> String;
    /// `device_class.device_kind(guid, name)`: "keyboard", "osc", "logical_device",
    /// "xbox", "vjoy" or "" for an external device.
    fn device_kind(&self, guid: &str, name: &str) -> String;
    /// `_take_device_photo`'s test: the picture's embedded key equals
    /// `store.background_key(doc, base)`.
    fn photo_key_matches(&self, data: &[u8], doc: &Doc, base: &Path) -> bool;
    /// `store.write_device_photo(base, data)`.
    fn write_device_photo(&self, base: &Path, data: &[u8]) -> io::Result<()>;
    /// `store.known_devices()`: one row per device here, plugged in or not.
    fn known_devices(&self) -> Vec<KnownDevice>;
    /// `store.makes_device_photo(doc)`: input modules only.
    fn makes_device_photo(&self, doc: &Doc) -> bool;
    /// `_stage_images`: writes the pack's pictures where the window can show them and
    /// returns the picture URLs by file name (the folder is dropped by the caller later).
    fn stage_images(&self, files: &Pictures) -> HashMap<String, String>;
    /// `store.id_key(name, guid)`.
    fn id_key(&self, name: &str, guid: &str) -> String;
    /// `store.dir_of_id(key)`: the device folder with this id (None: it has none).
    fn dir_of_id(&self, key: &str) -> Option<PathBuf>;
    /// `store.device_dir(name, guid)`: the device's folder (it may not exist yet).
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.shown_name_of(name, guid)`.
    fn shown_name_of(&self, name: &str, guid: &str) -> String;
    /// `device_zip._folder_of(name, guid, key)`: the folder the device already has, by its
    /// id alone.
    fn existing_device_folder(&self, name: &str, guid: &str, key: &str) -> Option<PathBuf>;
    /// `device_zip._new_folder(name, guid, key, existing)`: (the folder to unpack into, the
    /// folder this call made: None when it was there).
    fn new_device_folder(
        &self,
        name: &str,
        guid: &str,
        key: &str,
        existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)>;
    /// `store.write_file(path, data)`: the bytes as they are.
    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    /// `store._dirs_changed()`: the folder index is built again at the next lookup.
    fn dirs_changed(&self);
    /// A device folder an undone import made was removed (`key`: the id it held): the stick's
    /// numbered name goes with it (02 S13).
    fn folder_gone(&self, _key: &str) {}
}

/// An OSC input a reference resolved to: (type name, number).
pub type OscIdent = (String, i64);

/// The Logical Device's and OSC's own files.
pub trait PackWorld {
    /// `LogicalDevice().by_uid(uid) is not None`.
    fn logical_by_uid(&self, uid: &str) -> bool;
    /// `LogicalDevice().exists(Identifier(kind, number))`.
    fn logical_exists(&self, kind: InputType, number: i64) -> bool;
    /// `LogicalDevice().create(kind, input_id=number, uid=uid)`: (its uid, its number).
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String>;
    /// Takes a created input back out (the all-or-nothing rollback).
    fn logical_remove(&self, uid: &str);
    /// `logical_device_file.save(who=WHO)`.
    fn logical_save(&self) -> Result<(), String>;
    /// `osc_persist.resolve_osc_reference(uid, kind, number)`: the input it is now (None:
    /// not found) and the permanent id found.
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>);
    /// `_create_osc_row(row)`: the new row's uid (None: it can't be made).
    fn osc_create(&self, row: &Doc) -> Option<String>;
    /// `osc_device_file.save(who=WHO)`.
    fn osc_save(&self) -> Result<(), String>;
    /// `LogicalDevice().identifier_of_uid(uid)`: the input it is now (None: not found).
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)>;
    /// `LogicalDevice().delete(ident)`.
    fn logical_delete(&self, kind: InputType, number: i64);
    /// `osc_rows().by_uid(uid)`: the input and its label (None: not found).
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)>;
    /// `osc_rows().delete(uid)`.
    fn osc_delete(&self, uid: &str);
    /// OSC's targets, {id, name, host, port} each (none when its file can't be read).
    fn osc_targets(&self) -> Vec<Doc>;
    /// Adds a target with the id it has, and saves OSC's file.
    fn osc_target_add(&self, target: &Doc) -> Result<(), String>;
    /// Takes an added target out again, and saves OSC's file.
    fn osc_target_remove(&self, id: &str);
    /// `output.vjoy_driver_problem()`: (problem, hint), "" when the driver is fine.
    fn vjoy_driver_problem(&self) -> (String, String);
    /// `output.vjoy_exists(n)`.
    fn vjoy_exists(&self, number: i64) -> bool;
    /// `output.xbox_driver_problem()`: (problem, hint), "" when the driver is fine.
    fn xbox_driver_problem(&self) -> (String, String);
    /// `_key_label(ident)`: a Keyboard key's name from its key id.
    fn key_label(&self, ident: &str) -> String;
}

/// No Logical Device and no OSC file: nothing is found, nothing can be made.
pub struct NoWorld;

impl PackWorld for NoWorld {
    fn logical_by_uid(&self, _uid: &str) -> bool {
        false
    }
    fn logical_exists(&self, _kind: InputType, _number: i64) -> bool {
        false
    }
    fn logical_create(
        &self,
        _kind: InputType,
        _number: i64,
        _uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        Err("There is no Logical Device here.".to_owned())
    }
    fn logical_remove(&self, _uid: &str) {}
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        _uid: Option<&str>,
        _kind: InputType,
        _number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        (None, None)
    }
    fn osc_create(&self, _row: &Doc) -> Option<String> {
        None
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn logical_delete(&self, _kind: InputType, _number: i64) {}
    fn osc_row_of_uid(&self, _uid: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, _uid: &str) {}
    fn osc_targets(&self) -> Vec<Doc> {
        Vec::new()
    }
    fn osc_target_add(&self, _target: &Doc) -> Result<(), String> {
        Err("There is no OSC file here.".to_owned())
    }
    fn osc_target_remove(&self, _id: &str) {}
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn vjoy_exists(&self, _number: i64) -> bool {
        true
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        match crate::pyfloat::python_int(ident).ok_or(()) {
            Ok(n) => format!("Key {}", n & 0xFFFF),
            Err(_) => format!("Key {ident}"),
        }
    }
}

// ---- small Python-shaped helpers --------------------------------------------------

/// Python `bool(x)`.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `str(x)`.
fn py_str(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `str(a or b or ... or "")`.
fn first_text(vals: &[Option<&Value>]) -> String {
    vals.iter()
        .flatten()
        .find(|v| truthy(v))
        .map(|v| py_str(v))
        .unwrap_or_default()
}

/// Python `int(x)` for a JSON value (None: it raises).
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite() && f.abs() < 9.0e18)
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Python `int(x)` that raises: the exception's message.
fn py_int_strict(v: &Value) -> Result<i64, String> {
    py_int(v).ok_or_else(|| match v {
        Value::String(s) => format!("invalid literal for int() with base 10: '{s}'"),
        Value::Array(_) => {
            "int() argument must be a string, a bytes-like object or a real number, not 'list'"
                .to_owned()
        }
        Value::Object(_) => {
            "int() argument must be a string, a bytes-like object or a real number, not 'dict'"
                .to_owned()
        }
        other => format!("cannot convert {other} to int"),
    })
}

/// `" ".join(text.split())`.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn object(v: Option<&Value>) -> Option<&Doc> {
    v.and_then(Value::as_object)
}

/// A dict's value, or `{}`.
fn dict_of(v: Option<&Value>) -> Doc {
    object(v).cloned().unwrap_or_default()
}

/// `Path(text).name`: the last part, either separator; "" for "." and "".
pub(crate) fn path_name(text: &str) -> String {
    let trimmed = text.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or("");
    if name == "." {
        String::new()
    } else {
        name.to_owned()
    }
}

/// `Path(name).suffix`.
fn suffix_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

fn stem_of(name: &str) -> &str {
    &name[..name.len() - suffix_of(name).len()]
}

/// `json.dumps(doc, indent=2) + "\n"` (non-ASCII as `\uXXXX`, as Python writes it).
pub fn module_text(doc: &Doc) -> String {
    let mut out = crate::device_zip::dumps_indent2(&Value::Object(doc.clone()));
    out.push('\n');
    out
}

/// UUID-shaped text in `text` (`_UUID_RE.findall`): (offset, text).
fn uuid_spans(text: &str) -> Vec<(usize, &str)> {
    let bytes = text.as_bytes();
    let shape = [8usize, 4, 4, 4, 12];
    let mut out = Vec::new();
    let mut i = 0;
    while i + 36 <= bytes.len() {
        let mut pos = i;
        let mut ok = true;
        for (g, len) in shape.iter().enumerate() {
            if !bytes[pos..pos + len].iter().all(u8::is_ascii_hexdigit) {
                ok = false;
                break;
            }
            pos += len;
            if g < 4 {
                if bytes[pos] != b'-' {
                    ok = false;
                    break;
                }
                pos += 1;
            }
        }
        if ok {
            out.push((i, &text[i..i + 36]));
            i += 36;
        } else {
            i += 1;
        }
    }
    out
}

/// `_swap_ids`: the blocks with each moved action id replaced.
fn swap_ids(blocks: &[String], moves: &[(String, String)]) -> Vec<String> {
    if moves.is_empty() {
        return blocks.to_vec();
    }
    // The first move of an id is the one that counts.
    let mut new_ids: HashMap<&str, &str> = HashMap::new();
    for (old, new) in moves {
        new_ids.entry(old).or_insert(new);
    }
    blocks
        .iter()
        .map(|block| {
            let mut out = String::with_capacity(block.len());
            let mut last = 0;
            for (at, found) in uuid_spans(block) {
                out.push_str(&block[last..at]);
                let key = found.to_ascii_lowercase();
                match new_ids.get(key.as_str()) {
                    Some(new) => out.push_str(new),
                    None => out.push_str(found),
                }
                last = at + found.len();
            }
            out.push_str(&block[last..]);
            out
        })
        .collect()
}

fn find_child_mut<'a>(node: &'a mut Element, tag: &str) -> Option<&'a mut Element> {
    node.children.iter_mut().find_map(|n| match n {
        Node::Element(e) if e.tag == tag => Some(e),
        _ => None,
    })
}

/// `node.findtext(tag)`: "" for an empty element, None when there is none.
fn find_text(node: &Element, tag: &str) -> Option<String> {
    node.child(tag).map(|c| c.text().unwrap_or_default())
}

/// A number the Python reads with `int(...)` of an `input-id`: digits, or a UUID's value.
fn parse_id(text: &str) -> Option<u128> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        return text.parse().ok();
    }
    let n = normalize_uuid(text);
    let hex: String = n.chars().filter(|c| *c != '-').collect();
    if hex.len() == 32 && n.len() == 36 {
        return u128::from_str_radix(&hex, 16).ok();
    }
    None
}

/// `(InputType, number)` of an input block (`read_subelement` twice); None on any error.
fn input_ref(node: &Element) -> Option<(InputType, u128)> {
    let kind_text = node.child("input-type")?.text()?;
    if kind_text != kind_text.trim() {
        return None;
    }
    let kind = InputType::from_name(&kind_text).ok()?;
    let number = parse_id(&node.child("input-id")?.text()?)?;
    Some((kind, number))
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

// ---- picture references and document helpers (store.py) ---------------------------

/// `store.normal_ref`: any stored picture reference as `pictures/<file name>`.
fn normal_ref(stored: &str) -> String {
    let text = stored.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    let b = text.as_bytes();
    let absolute = lower.starts_with("file:")
        || text.starts_with("\\\\")
        || text.starts_with("//")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'));
    if absolute {
        return text.to_owned();
    }
    let name = path_name(&text.replace('\\', "/"));
    if name.is_empty() {
        String::new()
    } else {
        picture_ref(&name)
    }
}

/// `store.picture_ref`: `pictures/<name>`.
fn picture_ref(name: &str) -> String {
    format!("{PICTURES}/{}", path_name(&name.replace('\\', "/")))
}

/// `store.device_image_ref`.
fn device_image_ref(doc: &Doc) -> String {
    match doc.get(DEVICE_IMAGE_KEY) {
        Some(Value::String(s)) => normal_ref(s),
        _ => String::new(),
    }
}

/// `store.is_background`.
fn is_background(node: &Value) -> bool {
    node.get("plane").and_then(Value::as_str) == Some("background")
}

fn is_picture(node: &Value) -> bool {
    node.is_object()
        && (node.get("kind").and_then(Value::as_str) == Some("image")
            || node.get("shape").and_then(Value::as_str) == Some("image"))
}

/// `store._layer_refs`: the pictures the map's layers name, as stored.
fn layer_refs(doc: &Doc) -> BTreeSet<String> {
    fn walk(v: &Value, refs: &mut BTreeSet<String>) {
        match v {
            Value::Object(map) => {
                let image = map.get("shape").and_then(Value::as_str) == Some("image")
                    || map.get("kind").and_then(Value::as_str) == Some("image");
                if image {
                    if let Some(src) = map.get("src").filter(|s| truthy(s)) {
                        refs.insert(py_str(src).trim().to_owned());
                    }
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
    let mut refs = BTreeSet::new();
    if let Some(nodes) = doc.get("nodes") {
        walk(nodes, &mut refs);
    }
    refs.remove("");
    refs
}

/// `store.named_refs` without the device's background picture: that one is only ever in
/// the pack's files, never a string of the document, so it can't change a document.
fn named_refs(doc: &Doc) -> BTreeSet<String> {
    let mut refs = layer_refs(doc);
    let image = device_image_ref(doc);
    if !image.is_empty() {
        refs.insert(image);
    }
    refs
}

/// `device_zip.replace_strings`.
fn replace_strings(value: &Value, mapping: &HashMap<String, String>) -> Value {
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
        other => other.clone(),
    }
}

/// `_gmap_ref`: a device folder's `pictures/x` as the import's `x`.
fn gmap_ref(r: &str) -> String {
    let plain = r.replace('\\', "/");
    match plain.strip_prefix("pictures/") {
        Some(rest) => rest.to_owned(),
        None => r.to_owned(),
    }
}

fn plain_refs(doc: &Doc) -> Doc {
    let mapping: HashMap<String, String> = named_refs(doc)
        .into_iter()
        .map(|r| {
            let plain = gmap_ref(&r);
            (r, plain)
        })
        .collect();
    match replace_strings(&Value::Object(doc.clone()), &mapping) {
        Value::Object(map) => map,
        _ => Doc::new(),
    }
}

/// `store.normalize_layout`.
pub fn normalize_layout(raw: &Value) -> Value {
    let raw = raw.as_object().cloned().unwrap_or_default();
    let clean = |v: &Value| {
        py_str(&if truthy(v) {
            v.clone()
        } else {
            Value::String(String::new())
        })
        .trim()
        .to_owned()
    };
    let mut groups: Vec<String> = Vec::new();
    if let Some(list) = raw.get("groups").and_then(Value::as_array) {
        for name in list {
            let text = clean(name);
            if !text.is_empty() && !groups.contains(&text) {
                groups.push(text);
            }
        }
    }
    let mut order: Vec<String> = Vec::new();
    if let Some(list) = raw.get("order").and_then(Value::as_array) {
        for key in list {
            let text = clean(key);
            if !text.is_empty() && !order.contains(&text) {
                order.push(text);
            }
        }
    }
    let mut group_of = Doc::new();
    if let Some(found) = raw.get("group_of").and_then(Value::as_object) {
        for (key, name) in found {
            let text = clean(name);
            if !key.trim().is_empty() && groups.contains(&text) {
                group_of.insert(key.trim().to_owned(), Value::String(text));
            }
        }
    }
    let mut out = Doc::new();
    out.insert(
        "groups".into(),
        Value::Array(groups.into_iter().map(Value::String).collect()),
    );
    out.insert(
        "order".into(),
        Value::Array(order.into_iter().map(Value::String).collect()),
    );
    out.insert("group_of".into(), Value::Object(group_of));
    Value::Object(out)
}

fn layout_is_empty(layout: &Value) -> bool {
    let empty = |k: &str| match layout.get(k) {
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        _ => true,
    };
    empty("groups") && empty("order") && empty("group_of")
}

/// `store.doc_direction`: "dest" or "source".
fn doc_direction(doc: &Doc, exported_name: &str) -> &'static str {
    let label = dict_of(doc.get("pack"));
    let named = first_text(&[doc.get("device"), label.get("exportedName")]);
    let named = if named.is_empty() {
        exported_name.to_owned()
    } else {
        named
    };
    if is_output_name(&named) {
        return "dest";
    }
    let raw = doc
        .get("direction")
        .map(py_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    match raw.as_str() {
        "source" => "source",
        "dest" => "dest",
        _ => {
            if is_output_name(exported_name) {
                "dest"
            } else {
                "source"
            }
        }
    }
}

/// `store.safe_picture_name`.
pub fn safe_picture_name(name: &str, fallback: &str) -> String {
    let raw = path_name(&name.replace('\\', "/"));
    if raw.is_empty() {
        return fallback.to_owned();
    }
    let kept: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut out = kept.trim_matches(|c| c == '.' || c == '_').to_owned();
    if out.is_empty() {
        out = fallback.to_owned();
    }
    if !PICTURE_EXT.contains(&suffix_of(&out).to_lowercase().as_str()) {
        out.push_str(suffix_of(fallback));
    }
    out
}

/// `member_kind(node, member)`: "btn", "axis" or "hat".
pub(crate) fn member_kind(node: &Value, member: &Value) -> &'static str {
    let own = member
        .get("kind")
        .filter(|v| truthy(v))
        .map(py_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    match own.as_str() {
        "axis" => "axis",
        "hat" => "hat",
        "btn" | "button" => "btn",
        _ => {
            if node.get("kind").and_then(Value::as_str) == Some("axis_stack") {
                "axis"
            } else {
                "btn"
            }
        }
    }
}

fn friendly_kind(kind: &str) -> &'static str {
    match kind {
        "btn" | "button" => "button",
        "axis" => "axis",
        "hat" => "hat",
        _ => "",
    }
}

/// `_node_controls`: (kind, number) pairs a map node stands for.
fn node_controls(node: &Value) -> BTreeSet<(String, i64)> {
    let mut found = BTreeSet::new();
    let kind = node.get("kind").map(py_str).unwrap_or_default();
    if kind == "image" {
        return found;
    }
    if let Some(n) = node.get("hwId").filter(|v| !v.is_null()).and_then(py_int) {
        found.insert((kind.clone(), n));
    }
    if let Some(members) = node.get("members").and_then(Value::as_array) {
        for member in members.iter().filter(|m| m.is_object()) {
            if let Some(n) = member.get("hwId").and_then(py_int) {
                found.insert((member_kind(node, member).to_owned(), n));
            }
        }
    }
    found
}

/// `claim_ids(claim, kind)`: the positive ids of one bucket, sorted.
fn claim_ids(claim: &Doc, bucket: &str) -> BTreeSet<i64> {
    claim
        .get(bucket)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(py_int).filter(|n| *n > 0).collect())
        .unwrap_or_default()
}

/// `_checked_ids(doc)`: the checked buttons, axes and hats.
pub fn checked_ids(doc: &Doc) -> (BTreeSet<i64>, BTreeSet<i64>, BTreeSet<i64>) {
    let claim = dict_of(doc.get("claim"));
    (
        claim_ids(&claim, "buttons"),
        claim_ids(&claim, "axes"),
        claim_ids(&claim, "hats"),
    )
}

/// The keys a Keyboard file claims, in its order, and whether it was saved with none ticked
/// (`claim.keysChosen`): part of "Checked controls" with the buttons, axes and hats.
pub fn checked_keys(doc: &Doc) -> (Vec<i64>, bool) {
    let claim = dict_of(doc.get("claim"));
    let mut keys: Vec<i64> = Vec::new();
    if let Some(items) = claim.get("keys").and_then(Value::as_array) {
        for n in items.iter().filter_map(py_int).filter(|n| *n > 0) {
            if !keys.contains(&n) {
                keys.push(n);
            }
        }
    }
    let chosen = claim.get("keysChosen").is_some_and(truthy);
    (keys, chosen)
}

fn controls_of(buttons: &BTreeSet<i64>, axes: &BTreeSet<i64>, hats: &BTreeSet<i64>) -> Controls {
    let mut out = Controls::new();
    out.insert("button".into(), buttons.iter().copied().collect());
    out.insert("axis".into(), axes.iter().copied().collect());
    out.insert("hat".into(), hats.iter().copied().collect());
    out
}

// ---- reading a pack ---------------------------------------------------------------

/// The pack's pictures, or its sounds, by plain name, in zip order (a Python dict's order).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pictures(Vec<(String, Vec<u8>)>);

impl Pictures {
    /// `dict[name] = data`: a name seen again keeps its place and takes the new data.
    fn set(&mut self, name: &str, data: &[u8]) {
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = data.to_vec(),
            None => self.0.push((name.to_owned(), data.to_vec())),
        }
    }

    /// `dict.setdefault(name, data)`.
    fn set_default(&mut self, name: &str, data: &[u8]) {
        if !self.contains_key(name) {
            self.0.push((name.to_owned(), data.to_vec()));
        }
    }

    pub fn get(&self, name: &str) -> Option<&Vec<u8>> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, d)| d)
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(n, _)| n)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> {
        self.0.iter().map(|(n, d)| (n, d))
    }
}

/// `_read_zip`'s answer: the module file with its pictures by plain name and its label
/// in `doc["pack"]`, the bindings' wires and output modules, every picture.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub doc: Doc,
    pub wires: Doc,
    pub outputs: Vec<Doc>,
    pub files: Pictures,
    /// The sounds its actions use, by plain name (`sounds/<name>`, 08 S136).
    pub sounds: Pictures,
    pub gmap: Value,
}

fn error_text(e: crate::error::GremlinError) -> String {
    match e {
        crate::error::GremlinError::Gremlin(m) => m.into_string(),
        other => other.to_string(),
    }
}

/// `pack_checks.wires_problem` ("" when nothing is wrong).
pub fn wires_problem(wires: &Value) -> String {
    let is_block = |v: &Value| v.as_str().is_some_and(|t| parse_element(t).is_ok());
    let Some(wires) = wires.as_object() else {
        return "Its wires.json isn't a document.".into();
    };
    match wires.get("modes") {
        None | Some(Value::Null) => {}
        Some(Value::Array(modes)) => {
            for mode in modes {
                let Some(mode) = mode.as_object() else {
                    return "Its wires.json has a mode that isn't a document.".into();
                };
                let name = mode.get("name");
                if let Some(n) = name {
                    if !n.is_null() && !n.is_string() {
                        return "Its wires.json has a mode whose name isn't text.".into();
                    }
                }
                let shown = name
                    .filter(|n| truthy(n))
                    .map(py_str)
                    .unwrap_or_else(|| "Default".into());
                let label = format!("mode \"{shown}\"");
                match mode.get("lines") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(l)) if l.iter().all(Value::is_string) => {}
                    _ => {
                        return format!(
                            "Its wires.json has lines in {label} that aren't a list of text."
                        )
                    }
                }
                match mode.get("inputs") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(l)) if l.iter().all(is_block) => {}
                    _ => {
                        return format!("Its wires.json has inputs in {label} that can't be read.")
                    }
                }
            }
        }
        Some(_) => return "Its wires.json has modes that aren't a list.".into(),
    }
    match wires.get("actions") {
        None | Some(Value::Null) => {}
        Some(Value::Array(l)) if l.iter().all(is_block) => {}
        _ => return "Its wires.json has actions that can't be read.".into(),
    }
    match wires.get("tree") {
        None | Some(Value::Null) => {}
        Some(Value::Object(t)) if t.values().all(|v| v.is_string() || v.is_null()) => {}
        _ => return "Its wires.json has a mode tree that isn't a document.".into(),
    }
    match wires.get("osc") {
        None | Some(Value::Null) | Some(Value::Array(_)) => {}
        Some(_) => return "Its wires.json has OSC rows that aren't a list.".into(),
    }
    String::new()
}

/// A device file that can't be read, in plain words (gripe 92); the exact cause goes to the log.
pub(crate) fn plain_pack_problem(cause: &str) -> String {
    log::warn!(target: "system", "A device file could not be read: {cause}");
    crate::device_pack::xml_error::plain_read_reason(
        crate::device_pack::xml_error::FileKind::DeviceFile,
        cause,
    )
}

/// `_read_zip(path)` over the file's bytes: `Err` is the reason it can't be read.
pub fn read_zip(bytes: &[u8]) -> Result<Loaded, String> {
    if bytes.is_empty() {
        return Err(plain_pack_problem("no element found"));
    }
    let pack = DevicePack::read(bytes).map_err(error_text)?;
    if let Some(wires) = &pack.wires {
        let problem = wires_problem(wires);
        if !problem.is_empty() {
            return Err(plain_pack_problem(
                &problem.replace("wires.json", "bindings/wires.json"),
            ));
        }
    }
    let label = pack.gmap.as_object().cloned().unwrap_or_default();
    let mut doc: Doc = match &pack.module {
        None => {
            let mut damaged = Doc::new();
            damaged.insert("file".into(), "module.json".into());
            damaged.insert(
                "reason".into(),
                label.get("damaged").map(py_str).unwrap_or_default().into(),
            );
            let mut d = Doc::new();
            d.insert("damaged".into(), Value::Object(damaged));
            d
        }
        Some(Value::Object(module)) => plain_refs(module),
        Some(_) => Doc::new(),
    };
    let name = first_text(&[label.get("deviceName"), label.get("device")])
        .trim()
        .to_owned();
    let exported_id = label.get("id").map(py_str).unwrap_or_default();
    if !doc.contains_key("device") {
        doc.insert("device".into(), name.clone().into());
    }
    let plain: String = exported_id
        .trim()
        .replace(['{', '}', '-'], "")
        .chars()
        .collect();
    let guid_like = plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit());
    let exported_guid = if guid_like {
        let h = plain.to_uppercase();
        format!(
            "{{{}-{}-{}-{}-{}}}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    } else {
        String::new()
    };
    let exported_on: String = label
        .get("exportedAt")
        .map(py_str)
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect();
    let mut pack_label = Doc::new();
    pack_label.insert("exportedName".into(), name.into());
    pack_label.insert("exportedGuid".into(), exported_guid.into());
    pack_label.insert("format".into(), 1.into());
    pack_label.insert("program".into(), first_text(&[label.get("app")]).into());
    pack_label.insert("exportedOn".into(), exported_on.into());
    pack_label.insert(
        "author".into(),
        collapse_or_trim(&first_text(&[label.get("madeBy")])).into(),
    );
    pack_label.insert(
        "note".into(),
        first_text(&[label.get("note")]).trim().to_owned().into(),
    );
    doc.insert("pack".into(), Value::Object(pack_label));
    // Python's dicts keep the zip's order: pictures, then output modules and theirs.
    let members = PackMembers::read(bytes).map_err(error_text)?;
    let mut files = Pictures::default();
    let mut sounds = Pictures::default();
    let mut slugs: Vec<String> = Vec::new();
    let mut out_files: Vec<(String, String, Vec<u8>)> = Vec::new();
    for (name, data) in &members.members {
        if let Some(rest) = name.strip_prefix("bindings/outputs/") {
            if !rest.contains('/') && rest.to_lowercase().ends_with(".json") {
                let slug = rest[..rest.len() - ".json".len()].to_owned();
                if !slugs.contains(&slug) {
                    slugs.push(slug);
                }
            } else if let Some((slug, inner)) = rest.split_once('/') {
                let file = pack_safe_member(inner);
                if !file.is_empty() {
                    out_files.push((slug.to_owned(), file.to_owned(), data.clone()));
                }
            }
            continue;
        }
        let sound = sounds::safe_sound_member(name);
        if !sound.is_empty() {
            sounds.set(sound, data);
            continue;
        }
        let file = pack_safe_member(name);
        if !file.is_empty() {
            files.set(file, data);
        }
    }
    let mut outputs = Vec::new();
    for slug in &slugs {
        let Some(out) = pack.outputs.get(slug) else {
            continue;
        };
        let out = out.as_object().cloned().unwrap_or_default();
        let mut out = plain_refs(&out);
        let mut out_label = dict_of(out.get("pack"));
        if !out_label.contains_key("slug") {
            out_label.insert("slug".into(), slug.clone().into());
        }
        out.insert("pack".into(), Value::Object(out_label));
        outputs.push(out);
        for (s2, file, data) in &out_files {
            if s2 == slug {
                files.set_default(file, data);
            }
        }
    }
    let wires = pack
        .wires
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    Ok(Loaded {
        doc,
        wires,
        outputs,
        files,
        sounds,
        gmap: pack.gmap,
    })
}

/// `" ".join(text.split())` for `madeBy` (the label's, which `read_gmap` already
/// collapses), then `.strip()`.
fn collapse_or_trim(text: &str) -> String {
    collapse(text)
}

/// `_too_new`: why a pack from a newer program can't be read ("" when it can).
pub fn too_new(doc: &Doc) -> String {
    let label = dict_of(doc.get("pack"));
    let made = label
        .get("format")
        .filter(|v| truthy(v))
        .and_then(py_int)
        .unwrap_or(1);
    if made <= PACK_FORMAT {
        return String::new();
    }
    let program = first_text(&[label.get("program")]).trim().to_owned();
    let by = if program.is_empty() {
        String::new()
    } else {
        format!(" (version {program})")
    };
    format!("This file was made by a newer Gremlin-Platforms{by}. Update the program to import it.")
}

fn pack_label(doc: &Doc) -> Doc {
    dict_of(doc.get("pack"))
}

/// The window's piece ids of a pack's input device (`_module_items` with prefix `in.`,
/// then the pictures): the Library's `pack_item_ids`.
pub fn item_ids(loaded: &Loaded) -> Result<PackIds, String> {
    let doc = &loaded.doc;
    let newer = too_new(doc);
    if !newer.is_empty() {
        return Err(newer);
    }
    let mut arcs: Vec<String> = Vec::new();
    if let Some(nodes) = doc.get("nodes").and_then(Value::as_array) {
        for node in nodes.iter().filter(|n| is_picture(n)) {
            let arc = path_name(&node.get("src").map(py_str).unwrap_or_default());
            if !arc.is_empty() && loaded.files.contains_key(&arc) && !arcs.contains(&arc) {
                arcs.push(arc);
            }
        }
    }
    let mut ids: Vec<String> = Vec::new();
    let claim = dict_of(doc.get("claim"));
    let friendly = dict_of(claim.get("friendly"));
    let (buttons, axes, hats) = checked_ids(doc);
    let (keys, keys_chosen) = checked_keys(doc);
    if !(buttons.is_empty()
        && axes.is_empty()
        && hats.is_empty()
        && keys.is_empty()
        && !keys_chosen)
    {
        ids.push("in.checks".into());
    }
    let labelled = |kind: &str, set: &BTreeSet<i64>| {
        set.iter().any(|n| {
            friendly
                .get(&format!("{kind}:{n}"))
                .filter(|v| truthy(v))
                .is_some_and(|v| !py_str(v).trim().is_empty())
        })
    };
    let named = |prefix: &str| {
        friendly
            .iter()
            .any(|(k, v)| k.starts_with(prefix) && truthy(v) && !py_str(v).trim().is_empty())
    };
    if labelled("button", &buttons)
        || labelled("axis", &axes)
        || labelled("hat", &hats)
        || named(OSC_NAME)
        || named(KEY_NAME)
    {
        ids.push("in.names".into());
    }
    if doc
        .get("calibration")
        .and_then(Value::as_object)
        .is_some_and(|c| {
            c.keys()
                .any(|k| py_int(&Value::String(k.clone())).is_some())
        })
    {
        ids.push("in.calibration".into());
    }
    if let Some(view) = doc.get("view").and_then(Value::as_object) {
        let known = VIEW_WORDS.iter().any(|k| view.contains_key(*k));
        let extra = view
            .keys()
            .any(|k| !VIEW_WORDS.contains(&k.as_str()) && k != "meters");
        let meters = view
            .get("meters")
            .and_then(Value::as_array)
            .is_some_and(|m| !m.is_empty());
        if known || extra || meters {
            ids.push("in.view".into());
        }
    }
    if let Some(layout) = doc.get(LAYOUT_KEY).filter(|v| v.is_object()) {
        if !layout_is_empty(&normalize_layout(layout)) {
            ids.push("in.groups".into());
        }
    }
    let image = device_image_ref(doc);
    let image_arc = path_name(&image);
    if !image_arc.is_empty() && loaded.files.contains_key(&image_arc) {
        ids.push("in.image".into());
    }
    if doc.get(LOGICAL_KEY).is_some_and(Value::is_object) {
        ids.push("in.logical".into());
    }
    if doc.get("inputs").is_some_and(Value::is_array)
        || doc.get("server").is_some_and(Value::is_object)
    {
        ids.push("in.osc".into());
    }
    let has_chip = doc
        .get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes.iter().filter(|n| n.is_object()).any(|node| {
                if is_background(node) || node.get("kind").and_then(Value::as_str) != Some("stack")
                {
                    return true;
                }
                node.get("members")
                    .and_then(Value::as_array)
                    .is_some_and(|m| m.iter().any(Value::is_object))
            })
        });
    if has_chip {
        ids.push("in.layout".into());
    }
    ids.extend(arcs.iter().map(|a| format!("pic:{a}")));
    let ui = dict_of(doc.get("ui"));
    if MAP_VIEW_KEYS.iter().any(|k| ui.contains_key(*k)) {
        ids.push("in.mapview".into());
    }
    if PRINT_KEYS.iter().any(|k| ui.contains_key(*k)) {
        ids.push("in.print".into());
    }
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    let modes = loaded
        .wires
        .get("modes")
        .and_then(Value::as_array)
        .map(|modes| {
            modes
                .iter()
                .filter_map(Value::as_object)
                .filter(|m| m.get("inputs").is_some_and(truthy))
                .map(|m| {
                    let name = first_text(&[m.get("name")]);
                    if name.is_empty() {
                        "Default".to_owned()
                    } else {
                        name
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(PackIds { input: ids, modes })
}

/// `_device_limits(guid)`: the buttons, axes and hats the connected device has.
pub fn device_limits(live: &[LiveDevice], guid: &str) -> Option<Controls> {
    // One key for every spelling (braces, dashes, case): the Library hands in the stored form
    // and the live list holds the driver's (gripe 37; `library_copy::same_stick` does the same).
    let want = guid_key(guid);
    if want.is_empty() {
        return None;
    }
    let dev = live.iter().find(|d| guid_key(&d.guid) == want)?;
    let count = dev.axis_count.max(0);
    let mut axes: HashSet<i64> = dev
        .axis_indices
        .iter()
        .take(count as usize)
        .copied()
        .filter(|a| *a != 0)
        .collect();
    if (axes.len() as i64) < count {
        axes = (1..=count).collect();
    }
    let mut out = Controls::new();
    out.insert("button".into(), (1..=dev.button_count.max(0)).collect());
    out.insert("axis".into(), axes);
    out.insert("hat".into(), (1..=dev.hat_count.max(0)).collect());
    Some(out)
}

/// `_vjoy_number`: N of "vJoy N" (0: not a vJoy name).
pub(crate) fn vjoy_number(name: &str) -> i64 {
    let lower = name.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("vjoy") else {
        return 0;
    };
    let digits = rest.trim();
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

// ---- the plan ----------------------------------------------------------------------

/// `_plan_wires`'s answer: what importing the ticked modes would write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub modes: Vec<String>,
    /// Wires per mode, in the order the modes came.
    pub counts: Vec<(String, i64)>,
    pub inputs: Vec<String>,
    pub actions: Vec<String>,
    pub left_out: Vec<String>,
    /// The Logical Device inputs any action names that aren't here.
    pub missing_logical: Vec<MissingLogical>,
    /// The OSC inputs a wire is on or any action names that aren't here.
    pub missing_osc: Vec<Doc>,
    /// The id of the device the file was made from ("": the file doesn't say).
    pub exported_guid: String,
    /// The ids of the other sticks the actions name (see `other_device_names`).
    pub other_devices: Vec<String>,
    /// The modes a Change Mode goes to that won't be in the profile (`match_modes` fills it).
    pub wrong_modes: Vec<String>,
    /// The Send OSC targets the import adds to OSC, as the file has them.
    pub osc_targets: Vec<Doc>,
    /// Each Send OSC target that is here under another id: the file's id, the id here.
    pub osc_target_moves: BTreeMap<String, String>,
    /// The Send OSC targets neither here nor in the file, by name.
    pub lost_osc_targets: Vec<String>,
}

impl Plan {
    fn count(&self, mode: &str) -> i64 {
        self.counts
            .iter()
            .find(|(m, _)| m == mode)
            .map_or(0, |(_, c)| *c)
    }

    fn set_count(&mut self, mode: &str, count: i64) {
        match self.counts.iter_mut().find(|(m, _)| m == mode) {
            Some(slot) => slot.1 = count,
            None => self.counts.push((mode.to_owned(), count)),
        }
    }
}

/// A mode tree: each mode and its parent ("" at the top).
pub type Tree = Vec<(String, String)>;

fn tree_of(wires: &Doc) -> Tree {
    wires
        .get("tree")
        .and_then(Value::as_object)
        .map(|t| {
            t.iter()
                .map(|(k, v)| (k.clone(), if truthy(v) { py_str(v) } else { String::new() }))
                .collect()
        })
        .unwrap_or_default()
}

fn tree_get<'a>(tree: &'a Tree, name: &str) -> Option<&'a str> {
    tree.iter()
        .find(|(n, _)| n == name)
        .map(|(_, p)| p.as_str())
}

/// `_is_osc_block`.
fn is_osc_block(node: &Element) -> bool {
    node.child("osc-uid").is_some()
        || guid_key(&find_text(node, "device-id").unwrap_or_default()) == guid_key(UUID_OSC)
}

fn osc_uid_of_block(node: &Element) -> Option<String> {
    let text = find_text(node, "osc-uid")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    (!text.is_empty()).then_some(text)
}

/// `_set_osc_ref`: the block's OSC input (type, number, `<osc-uid>` after `<input-id>`).
fn set_osc_ref(node: &mut Element, kind: &str, number: i64, uid: &str) {
    if let Some(t) = find_child_mut(node, "input-type") {
        t.set_text(kind);
    }
    let mut id_at = None;
    for (i, child) in node.children.iter().enumerate() {
        if matches!(child, Node::Element(e) if e.tag == "input-id") {
            id_at = Some(i);
            break;
        }
    }
    if let Some(i) = id_at {
        if let Node::Element(e) = &mut node.children[i] {
            e.set_text(&number.to_string());
        }
    }
    if let Some(u) = find_child_mut(node, "osc-uid") {
        u.set_text(uid);
        return;
    }
    let at = id_at.map_or(node.children.len(), |i| i + 1);
    node.children
        .insert(at, Node::Element(Element::with_text("osc-uid", uid)));
}

fn mode_here(profile: &ProfileModel, name: &str) -> String {
    if profile.mode_exists(name) {
        return name.to_owned();
    }
    let text = crate::pytext::casefold(&collapse(name));
    for existing in profile.mode_names() {
        if !text.is_empty() && crate::pytext::casefold(&collapse(&existing)) == text {
            return existing;
        }
    }
    name.to_owned()
}

/// `_match_modes`: the plan and mode tree with each pack mode under the name of the
/// look-alike mode this profile has (`add_mode` refuses look-alikes). A Change Mode goes to
/// the same names, and the modes it can't reach are in `wrong_modes`.
fn match_modes(profile: &ProfileModel, plan: &Plan, tree: &Tree) -> (Plan, Tree) {
    let mut wanted: Vec<String> = plan.modes.clone();
    wanted.extend(tree.iter().map(|(n, _)| n.clone()));
    let mut names: HashMap<String, String> = HashMap::new();
    for name in &wanted {
        names.insert(name.clone(), mode_here(profile, name));
    }
    for (_, parent) in tree {
        if !parent.is_empty() {
            names.insert(parent.clone(), mode_here(profile, parent));
        }
    }
    let mut moves = RefMoves::default();
    let mut wrong: Vec<String> = Vec::new();
    let coming = modes_to_come(&plan.modes, tree);
    for found in plan.actions.iter().flat_map(|block| refs_of(block)) {
        let PackRef::Mode(name) = found else {
            continue;
        };
        let here = mode_here(profile, &name);
        if here != name {
            moves.modes.insert(name, here);
        } else if !profile.mode_exists(&name) && !coming.contains(&name) && !wrong.contains(&name) {
            wrong.push(name);
        }
    }
    let mut matched = plan.clone();
    matched.wrong_modes = wrong;
    matched.actions = moved_blocks(&plan.actions, &moves);
    if names.iter().all(|(old, new)| old == new) {
        return (matched, tree.clone());
    }
    let map = |m: &str| names.get(m).cloned().unwrap_or_else(|| m.to_owned());
    let mut inputs = Vec::new();
    for block in &plan.inputs {
        let Ok(mut node) = parse_element(block) else {
            inputs.push(block.clone());
            continue;
        };
        if let Some(mode) = find_child_mut(&mut node, "mode") {
            let current = mode.text().unwrap_or_default();
            if names.contains_key(&current) {
                mode.set_text(&names[&current]);
            }
        }
        inputs.push(et_tostring(&node));
    }
    let mut modes: Vec<String> = Vec::new();
    for m in &plan.modes {
        let new = map(m);
        if !modes.contains(&new) {
            modes.push(new);
        }
    }
    matched.modes = modes;
    matched.counts = Vec::new();
    for (mode, count) in &plan.counts {
        let key = map(mode);
        let now = matched.count(&key);
        matched.set_count(&key, now + count);
    }
    matched.inputs = inputs;
    let new_tree = tree
        .iter()
        .map(|(name, parent)| {
            (
                map(name),
                if parent.is_empty() {
                    String::new()
                } else {
                    map(parent)
                },
            )
        })
        .collect();
    (matched, new_tree)
}

/// The ticked modes and the parents made with them (`ensure_modes`).
fn modes_to_come(modes: &[String], tree: &Tree) -> HashSet<String> {
    let mut coming: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = modes.to_vec();
    while let Some(name) = pending.pop() {
        let parent = tree_get(tree, &name).unwrap_or_default().to_owned();
        if coming.insert(name) && (modes.contains(&parent) || tree_get(tree, &parent).is_some()) {
            pending.push(parent);
        }
    }
    coming
}

/// What a wires import changed, for Restore Import (`_apply_wires`'s second answer).
#[derive(Debug, Clone, Default)]
pub struct WiresUndo {
    pub uid: String,
    /// Each replaced input as it was.
    pub restore: Vec<InputBack>,
    /// The inputs the import added.
    pub added: Vec<InputKey>,
    pub modes: Vec<String>,
    pub logical: Vec<String>,
    pub osc: Vec<String>,
    /// The ids of the Send OSC targets the import added.
    pub osc_targets: Vec<String>,
}

/// What Restore Import needs to put a replaced input back (`_input_back`).
#[derive(Debug, Clone)]
pub struct InputBack {
    pub key: InputKey,
    /// The input as it was, with no actions too (the input itself comes back).
    pub snapshot: InputSnapshot,
}

fn key_of(input: &Input) -> InputKey {
    InputKey {
        device_id: input.device_id.clone(),
        input_type: InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
        input_id: input.input_id.trim().parse().unwrap_or(0),
        mode: input.mode.clone(),
    }
}

fn mode_or_default(input: &Input) -> &str {
    if input.mode.is_empty() {
        "Default"
    } else {
        &input.mode
    }
}

/// `Python InputItem.to_xml` as text.
fn input_xml(input: &Input) -> String {
    et_tostring(&crate::profile_xml::input_element(input))
}

/// `Profile.roots_of`.
fn roots_of<'a>(inputs: impl IntoIterator<Item = &'a Input>) -> Vec<String> {
    inputs
        .into_iter()
        .flat_map(|i| i.bindings.iter().map(|b| b.root_action.clone()))
        .collect()
}

/// `parse_guid(text)` as the model's normalised id (None: not a UUID).
pub fn parse_guid(text: &str) -> Option<String> {
    let n = normalize_uuid(text);
    let ok = n.len() == 36
        && n.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(n)
}

/// The actions with everything they name moved.
fn moved_blocks(blocks: &[String], moves: &RefMoves) -> Vec<String> {
    blocks.iter().map(|block| rewrite(block, moves)).collect()
}

/// Moves everything the profile's actions name.
fn move_library(profile: &mut ProfileModel, moves: &RefMoves) {
    let ids: Vec<String> = profile
        .library()
        .iter()
        .filter_map(|action| action.attribute("id").map(str::to_owned))
        .collect();
    for id in ids {
        profile.edit_action_unnoted(&id, |action| {
            let text = et_tostring(action);
            let moved = rewrite(&text, moves);
            if moved != text {
                if let Ok(node) = parse_element(&moved) {
                    *action = node;
                }
            }
        });
    }
}

/// An output module's name in the window's answers (`Selection::outputs`).
fn slug_of(output: &Doc, folder_name: &dyn Fn(&str) -> String) -> String {
    let slug = first_text(&[dict_of(output.get("pack")).get("slug")]);
    if slug.is_empty() {
        folder_name(&output.get("device").map(py_str).unwrap_or_default())
    } else {
        slug
    }
}

/// The device an output module was exported from.
fn exported_name_of(output: &Doc) -> String {
    first_text(&[
        dict_of(output.get("pack")).get("exportedName"),
        output.get("device"),
    ])
}

/// The pad of an Xbox output's name (0: not one): "Xbox 360 2", "Xbox 2".
fn xbox_number(name: &str) -> i64 {
    if is_gremlin_xbox_name(name) {
        return i64::from(xbox_pad_of(name));
    }
    name.trim()
        .to_lowercase()
        .strip_prefix("xbox ")
        .and_then(|rest| rest.trim().parse::<i64>().ok())
        .filter(|pad| (1..=4).contains(pad))
        .unwrap_or(0)
}

/// The numbers the wires follow when an output is put on another one, as `number` reads
/// them from its name.
fn number_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
    number: fn(&str) -> i64,
) -> BTreeMap<i64, i64> {
    let mut moves = BTreeMap::new();
    for output in outputs {
        let target = targets.get(&slug_of(output, folder_name));
        let old = number(&exported_name_of(output));
        let new = number(target.map_or("", String::as_str));
        if old != 0 && new != 0 && old != new {
            moves.insert(old, new);
        }
    }
    moves
}

/// `_vjoy_moves`: the vJoy device numbers the wires follow when an output is put on
/// another vJoy.
fn vjoy_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
) -> BTreeMap<i64, i64> {
    number_moves(outputs, targets, folder_name, vjoy_number)
}

/// What the wires follow when outputs are put on another vJoy or Xbox pad (08 S118).
fn output_moves(
    outputs: &[Doc],
    targets: &BTreeMap<String, String>,
    folder_name: &dyn Fn(&str) -> String,
) -> RefMoves {
    RefMoves {
        vjoys: vjoy_moves(outputs, targets, folder_name),
        xboxes: number_moves(outputs, targets, folder_name, xbox_number),
        ..RefMoves::default()
    }
}

/// Why the outputs can't go where they are put: two of them on one vJoy or pad (08 S118).
/// "" when they can. An output counts when a piece of it is ticked, and every one does when
/// wires are ticked, as the wires follow them all.
fn output_clash(
    outputs: &[Doc],
    selection: &Selection,
    folder_name: &dyn Fn(&str) -> String,
) -> String {
    let key = |name: &str| match (vjoy_number(name), xbox_number(name)) {
        (0, 0) => collapse(name).to_lowercase(),
        (0, pad) => format!("xbox {pad}"),
        (vjoy, _) => format!("vjoy {vjoy}"),
    };
    let wires = selection.items.iter().any(|i| i.starts_with("wire:"));
    // (the name in the file, the name it goes onto, whether that is another one)
    let mut put: Vec<(String, String, bool)> = Vec::new();
    for output in outputs {
        let slug = slug_of(output, folder_name);
        let prefix = format!("out:{slug}.");
        if !wires && !selection.items.iter().any(|i| i.starts_with(&prefix)) {
            continue;
        }
        let from = exported_name_of(output);
        let onto = selection
            .outputs
            .get(&slug)
            .filter(|n| !n.trim().is_empty())
            .map_or_else(|| from.clone(), |n| collapse(n));
        let moved = key(&from) != key(&onto);
        let clash = put
            .iter()
            .find(|(_, other, was_moved)| key(other) == key(&onto) && (moved || *was_moved));
        if let Some((other, _, _)) = clash {
            return format!(
                "{other} and {from} can't both go onto {onto}. Choose another output for one \
                 of them."
            );
        }
        put.push((from, onto, moved));
    }
    String::new()
}

/// A pack that could not be opened: "This file can't be read." (gripe 92); Python's own
/// words (`[Errno 2] No such file or directory: 'path'`) go to the log.
pub fn read_failure(e: &std::io::Error, path: &str) -> String {
    plain_pack_problem(&crate::library::os_error_text(
        e,
        path,
        crate::library::OsStyle::Errno,
    ))
}

/// Who an import's writes name in History and the logs.
pub const WHO: &str = "Export / Import Device";

/// `_shown_path`: `<device folder>\module.json`.
pub fn shown_path(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(Path::file_name) {
        Some(parent) => format!("{}\\{name}", parent.to_string_lossy()),
        None => name,
    }
}

// ---- the import --------------------------------------------------------------------

/// What the window's rows picked (`apply_zip`'s `selection`).
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub items: Vec<String>,
    /// Output slug -> the module name it is put on.
    pub outputs: BTreeMap<String, String>,
    pub create_logical: bool,
    pub target_guid: String,
    /// The programs and profiles the user linked: the path in the file (`file_refs::shown`)
    /// -> the file on this PC (08 S137).
    pub links: BTreeMap<String, String>,
    /// A setup the user saved here: its programs and profiles stay linked as they are.
    pub keep_links: bool,
}

/// `apply_zip`'s answer, with what Restore Import needs.
#[derive(Debug, Clone, Default)]
pub struct ApplyOutcome {
    pub ok: bool,
    pub error: String,
    pub device: String,
    pub report: String,
    /// Every file the import wrote, with what it held before (None: new).
    pub files: Vec<Written>,
    pub wires: Option<WiresUndo>,
    /// Files were written and the wires were not (the answer is still "ok").
    pub partial: bool,
    /// The device folders this import made; Restore Import removes them again.
    pub made_dirs: Vec<PathBuf>,
}

impl ApplyOutcome {
    fn fail(error: impl Into<String>) -> ApplyOutcome {
        ApplyOutcome {
            error: error.into(),
            ..ApplyOutcome::default()
        }
    }
}

/// The Device Pack import: [`PackPort`] over a [`PackStore`] and a [`PackWorld`].
pub struct PackImport<'a> {
    pub store: &'a dyn PackStore,
    pub world: &'a dyn PackWorld,
    /// A new action id (`uuid.uuid4()`).
    pub new_id: &'a dyn Fn() -> String,
    /// What Export hides in a path, so the user's own file is known again (08 S116).
    pub places: Places,
}

impl<'a> PackImport<'a> {
    /// What the target stick has: the live list while it is plugged in (unchanged), else the
    /// owner's whole stored list (D-OFFLINE-EDIT, 10 S22, 08 S117).
    pub(crate) fn target_limits(&self, guid: &str) -> Option<Controls> {
        device_limits(&self.store.live_devices(), guid)
            .or_else(|| self.store.unplugged_limits(guid))
    }

    pub fn new(store: &'a dyn PackStore, world: &'a dyn PackWorld) -> PackImport<'a> {
        PackImport {
            store,
            world,
            new_id: &random_uuid,
            places: Places::default(),
        }
    }

    /// What the vJoy with this number has here (None: it isn't here).
    fn vjoy_limits(&self, number: i64) -> Option<Controls> {
        if number == 0 {
            return None;
        }
        let live = self.store.live_devices();
        let vjoy = live.iter().find(|d| d.is_virtual && d.vjoy_id == number)?;
        device_limits(&live, &vjoy.guid)
    }

    fn load(&self, pack: &str) -> Result<Loaded, String> {
        let bytes = std::fs::read(pack).map_err(|e| read_failure(&e, pack))?;
        read_zip(&bytes)
    }

    fn direction_for(&self, name: &str) -> &'static str {
        self.direction_of(name, "")
    }

    /// `store.direction_for(name, guid)`: "dest" for an output device (or a file marked
    /// dest), else "source".
    pub fn direction_of(&self, name: &str, guid: &str) -> &'static str {
        if is_output_name(name) {
            return "dest";
        }
        let path = self.store.module_file(name, guid);
        let doc = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| crate::pyjson::parse(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        if doc
            .get("direction")
            .map(py_str)
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            == "dest"
        {
            "dest"
        } else {
            "source"
        }
    }

    fn read_doc(&self, path: &Path) -> Option<Doc> {
        if !path.is_file() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        match crate::pyjson::parse(&text).ok()? {
            Value::Object(map) if !map.is_empty() => Some(map),
            _ => None,
        }
    }

    fn guid_by_name(&self, name: &str, guid: &str) -> String {
        if !guid.is_empty() {
            return guid.to_owned();
        }
        self.store
            .match_known_device(name, "")
            .map(|m| m.guid)
            .unwrap_or_default()
    }

    /// The Logical Device inputs the actions name that aren't here, each once. One named
    /// without a number (an axis of a Merge Axis, by its permanent id) gets a free number.
    fn missing_logical(&self, action_xml: &[String]) -> Vec<MissingLogical> {
        let here = |kind: &str, number: i64| {
            InputType::from_name(kind).is_ok_and(|t| self.world.logical_exists(t, number))
        };
        let mut missing: Vec<MissingLogical> = Vec::new();
        for found in action_xml.iter().flat_map(|block| refs_of(block)) {
            let PackRef::Logical { uid, kind, number } = found else {
                continue;
            };
            let is_here = if uid.is_empty() {
                number == 0 || here(&kind, number)
            } else {
                self.world.logical_by_uid(&uid)
            };
            if is_here || InputType::from_name(&kind).is_err() {
                continue;
            }
            let same = missing.iter().position(|(k, n, u)| {
                (!uid.is_empty() && *u == uid)
                    || (*k == kind && *n == number && (uid.is_empty() || u.is_empty()))
            });
            match same {
                Some(at) => {
                    if missing[at].1 == 0 {
                        missing[at].1 = number;
                    }
                    if missing[at].2.is_empty() {
                        missing[at].2 = uid;
                    }
                }
                None => missing.push((kind, number, uid)),
            }
        }
        for at in 0..missing.len() {
            if missing[at].1 == 0 {
                let kind = missing[at].0.clone();
                let taken = |n: i64| missing.iter().any(|(k, m, _)| *k == kind && *m == n);
                let free = (1..=999_i64).find(|n| !taken(*n) && !here(&kind, *n));
                missing[at].1 = free.unwrap_or(1);
            }
        }
        missing
    }

    /// `_missing_osc`: the OSC rows the input blocks are on or the actions name that OSC's
    /// file lacks.
    fn missing_osc(
        &self,
        inputs: &[String],
        action_xml: &[String],
        pack_rows: Option<&Value>,
    ) -> Vec<Doc> {
        let mut wanted: Vec<(String, String, i64)> = Vec::new();
        for block in inputs {
            let Ok(node) = parse_element(block) else {
                continue;
            };
            if !is_osc_block(&node) {
                continue;
            }
            let Some((_, number)) = input_ref(&node) else {
                continue;
            };
            wanted.push((
                osc_uid_of_block(&node).unwrap_or_default(),
                find_text(&node, "input-type").unwrap_or_default(),
                i64::try_from(number).unwrap_or(i64::MAX),
            ));
        }
        for found in action_xml.iter().flat_map(|block| refs_of(block)) {
            if let PackRef::Osc { uid, kind, number } = found {
                if !uid.is_empty() || number != 0 {
                    wanted.push((uid, kind, number));
                }
            }
        }
        let rows: Vec<&Doc> = pack_rows
            .and_then(Value::as_array)
            .map(|rows| rows.iter().filter_map(Value::as_object).collect())
            .unwrap_or_default();
        let mut missing: Vec<Doc> = Vec::new();
        for (uid, kind, number) in wanted {
            let Ok(input_type) = InputType::from_name(&kind) else {
                continue;
            };
            let by_uid = (!uid.is_empty()).then_some(uid.as_str());
            let (ident, _) = self.world.osc_resolve(by_uid, input_type, number);
            if ident.is_some() {
                continue;
            }
            let is_it = |row: &Doc| {
                let held = row.get("uid").map(py_str);
                by_uid.is_some() && held.as_deref() == by_uid
            };
            let row = match rows.iter().rev().copied().find(|row| is_it(row)) {
                Some(row) => row.clone(),
                None => {
                    let mut row = Doc::new();
                    row.insert("uid".into(), by_uid.map_or(Value::Null, Value::from));
                    row.insert("type".into(), kind.into());
                    row.insert("id".into(), number.into());
                    row.insert("label".into(), "".into());
                    row
                }
            };
            if !missing.iter().any(|held| *held == row || is_it(held)) {
                missing.push(row);
            }
        }
        missing
    }

    /// The Send OSC targets the actions name that aren't here (08 S120): the ones to add, the
    /// ones here under another id (the same name), and the names the file can't bring.
    fn plan_osc_targets(&self, plan: &mut Plan, pack_targets: Option<&Value>) {
        let wanted: Vec<(String, String)> = plan
            .actions
            .iter()
            .flat_map(|block| refs_of(block))
            .filter_map(|found| match found {
                PackRef::OscTarget { id, name } => Some((id, name)),
                _ => None,
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let text = |row: &Doc, key: &str| row.get(key).map(py_str).unwrap_or_default();
        let plain = |name: &str| crate::pytext::casefold(&collapse(name));
        let here = self.world.osc_targets();
        for (id, stored_name) in wanted {
            if here.iter().any(|t| text(t, "id") == id)
                || plan.osc_target_moves.contains_key(&id)
                || plan.osc_targets.iter().any(|t| text(t, "id") == id)
            {
                continue;
            }
            let row = pack_targets
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_object)
                .find(|t| text(t, "id") == id);
            let name = first_text(&[
                row.and_then(|r| r.get("name")),
                Some(&Value::from(stored_name)),
            ]);
            let same = here
                .iter()
                .find(|t| !plain(&name).is_empty() && plain(&text(t, "name")) == plain(&name));
            if let Some(same) = same {
                plan.osc_target_moves.insert(id, text(same, "id"));
            } else if let Some(row) = row {
                plan.osc_targets.push(row.clone());
            } else {
                let shown = if name.is_empty() { id } else { name };
                if !plan.lost_osc_targets.contains(&shown) {
                    plan.lost_osc_targets.push(shown);
                }
            }
        }
    }

    /// The other devices the file's actions use (08 S117), by name, or by id when this PC
    /// doesn't know them. The device the import goes onto is not another one.
    fn other_device_names(&self, plan: &Plan, target_guid: &str) -> Vec<String> {
        let target = parse_guid(target_guid).unwrap_or_default();
        plan.other_devices
            .iter()
            .filter(|id| **id != target)
            .map(|id| {
                self.store
                    .match_known_device("", id)
                    .map(|known| known.name)
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| id.clone())
            })
            .collect()
    }

    /// `_resolve_osc_inputs`: OSC input blocks on their inputs' current type and number
    /// (by permanent id); ones OSC's file doesn't have are left out (named).
    fn resolve_osc_inputs(&self, inputs: &[String]) -> (Vec<String>, Vec<String>) {
        let mut out = Vec::new();
        let mut left = Vec::new();
        for block in inputs {
            let Ok(mut node) = parse_element(block) else {
                out.push(block.clone());
                continue;
            };
            if !is_osc_block(&node) {
                out.push(block.clone());
                continue;
            }
            let uid = osc_uid_of_block(&node);
            let Some((kind, number)) = input_ref(&node) else {
                out.push(block.clone());
                continue;
            };
            let number_i = i64::try_from(number).unwrap_or(i64::MAX);
            let (ident, found) = self.world.osc_resolve(uid.as_deref(), kind, number_i);
            match (ident, found) {
                (Some((ident_type, ident_id)), Some(found)) => {
                    set_osc_ref(&mut node, &ident_type, ident_id, &found);
                    out.push(et_tostring(&node));
                }
                _ => {
                    let word = capitalize(&find_text(&node, "input-type").unwrap_or_default());
                    left.push(format!("{word} {number}"));
                }
            }
        }
        (out, left)
    }

    /// `_plan_wires(wires, chosen, limits)`: what importing the ticked modes would write,
    /// before anything changes.
    pub fn plan_wires(
        &self,
        loaded: &Loaded,
        chosen: &HashSet<String>,
        limits: Option<&Controls>,
    ) -> Plan {
        let wires = &loaded.wires;
        let mut plan = Plan::default();
        if let Some(modes) = wires.get("modes").and_then(Value::as_array) {
            for mode in modes.iter().filter_map(Value::as_object) {
                let name = {
                    let n = first_text(&[mode.get("name")]);
                    if n.is_empty() {
                        "Default".to_owned()
                    } else {
                        n
                    }
                };
                if !chosen.contains(&format!("wire:{name}")) {
                    continue;
                }
                plan.modes.push(name.clone());
                plan.set_count(&name, 0);
                let blocks = mode.get("inputs").and_then(Value::as_array);
                for block in blocks.into_iter().flatten() {
                    let text = py_str(block);
                    let parsed = parse_element(&text).ok().and_then(|n| input_ref(&n));
                    let (kind, number) = match parsed {
                        Some((k, n)) => (k.name().to_owned(), n),
                        None => (String::new(), 0),
                    };
                    if let Some(limits) = limits {
                        if let Some(has) = limits.get(&kind) {
                            let present = i64::try_from(number).is_ok_and(|n| has.contains(&n));
                            if !present {
                                let label = if kind == "axis" {
                                    axis_name_in(
                                        &loaded.doc,
                                        i64::try_from(number).unwrap_or(i64::MAX),
                                    )
                                } else {
                                    control_word("", &kind, &number.to_string())
                                };
                                if !plan.left_out.contains(&label) {
                                    plan.left_out.push(label);
                                }
                                continue;
                            }
                        }
                    }
                    plan.inputs.push(text);
                    let now = plan.count(&name);
                    plan.set_count(&name, now + 1);
                }
            }
        }
        let mut by_id: Vec<(String, String)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for block in wires
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let text = py_str(block);
            let Ok(node) = parse_element(&text) else {
                continue;
            };
            if let Some(aid) = node.attribute("id").filter(|a| !a.is_empty()) {
                let key = aid.to_lowercase();
                match at.get(&key) {
                    Some(n) => by_id[*n].1 = text,
                    None => {
                        at.insert(key.clone(), by_id.len());
                        by_id.push((key, text));
                    }
                }
            }
        }
        let mut reach: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = plan
            .inputs
            .iter()
            .flat_map(|b| uuid_spans(b).into_iter().map(|(_, f)| f.to_lowercase()))
            .collect();
        while let Some(aid) = pending.pop() {
            if reach.contains(&aid) {
                continue;
            }
            let Some((_, block)) = at.get(&aid).map(|n| &by_id[*n]) else {
                continue;
            };
            reach.insert(aid);
            pending.extend(uuid_spans(block).into_iter().map(|(_, f)| f.to_lowercase()));
        }
        plan.actions = by_id
            .into_iter()
            .filter(|(aid, _)| reach.contains(aid))
            .map(|(_, block)| block)
            .collect();
        plan.missing_logical = self.missing_logical(&plan.actions);
        plan.missing_osc = self.missing_osc(&plan.inputs, &plan.actions, wires.get("osc"));
        self.plan_osc_targets(&mut plan, wires.get("oscTargets"));
        let exported = first_text(&[pack_label(&loaded.doc).get("exportedGuid")]);
        plan.exported_guid = parse_guid(&exported).unwrap_or_default();
        let mut others: Vec<String> = Vec::new();
        for found in plan.actions.iter().flat_map(|block| refs_of(block)) {
            if let PackRef::Stick(id) = found {
                if id != plan.exported_guid && !others.contains(&id) {
                    others.push(id);
                }
            }
        }
        plan.other_devices = others;
        plan
    }

    /// `_action_id_moves`: the pack's action ids the profile still holds once the ticked
    /// modes' wires are gone, each with the new id the import gives it. An action the same
    /// device's other modes still use, unchanged, keeps its id: it stays shared (08 S69).
    /// `draft_held()` (actions an open editor holds) is not known here, so none are kept for
    /// it. `moves`: what the outputs follow.
    fn action_id_moves(
        &self,
        plan: &Plan,
        tree: &Tree,
        target_guid: &str,
        profile: Option<&ProfileModel>,
        moves: &RefMoves,
    ) -> Vec<(String, String)> {
        if plan.modes.is_empty() || target_guid.is_empty() {
            return Vec::new();
        }
        let (Some(profile), Some(uid)) = (profile, parse_guid(target_guid)) else {
            return Vec::new();
        };
        let (plan, _tree) = match_modes(profile, plan, tree);
        let (removed, kept) = split_inputs(profile, &uid, &plan.modes);
        let shared = shared_actions(profile, &moved_actions(&plan, &uid, moves), &uid, &kept);
        let keep: HashSet<&str> = reachable(profile.library(), &roots_of(kept.iter().copied()))
            .into_iter()
            .collect();
        let gone: HashSet<String> =
            reachable(profile.library(), &roots_of(removed.iter().copied()))
                .into_iter()
                .filter(|id| !keep.contains(id))
                .map(normalize_uuid)
                .collect();
        let library = profile.library().iter();
        let here: HashSet<String> = library
            .filter_map(|a| a.attribute("id").map(normalize_uuid))
            .collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut moves: Vec<(String, String)> = Vec::new();
        for block in &plan.actions {
            for (_, found) in uuid_spans(block) {
                let key = found.to_lowercase();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let id = normalize_uuid(found);
                if here.contains(&id) && !gone.contains(&id) && !shared.contains(&id) {
                    moves.push((key, (self.new_id)()));
                }
            }
        }
        moves
    }

    /// `_ensure_modes`: creates the modes that aren't in the profile, under their parent
    /// from the pack (a parent that isn't here: under Default). `created` has each mode made,
    /// also when a later one fails.
    fn ensure_modes(
        &self,
        profile: &mut ProfileModel,
        names: &[String],
        tree: &Tree,
        notes: &mut Vec<String>,
        created: &mut Vec<String>,
    ) -> Result<(), String> {
        fn ensure(
            profile: &mut ProfileModel,
            name: &str,
            chain: &[String],
            names: &[String],
            tree: &Tree,
            notes: &mut Vec<String>,
            created: &mut Vec<String>,
        ) -> Result<(), String> {
            if profile.mode_exists(name) || chain.iter().any(|c| c == name) {
                return Ok(());
            }
            let mut parent = tree_get(tree, name).unwrap_or("").to_owned();
            if !parent.is_empty()
                && !profile.mode_exists(&parent)
                && (names.contains(&parent) || tree_get(tree, &parent).is_some())
            {
                let mut deeper = chain.to_vec();
                deeper.push(name.to_owned());
                ensure(profile, &parent, &deeper, names, tree, notes, created)?;
            }
            if !parent.is_empty() && !profile.mode_exists(&parent) {
                let fallback = if profile.mode_exists("Default") {
                    "Default"
                } else {
                    ""
                };
                let place = if fallback.is_empty() {
                    "at the top level.".to_owned()
                } else {
                    format!("under {fallback}.")
                };
                notes.push(format!(
                    "{parent} isn't in this profile, so {name} was added {place}"
                ));
                parent = fallback.to_owned();
            }
            profile.add_mode(name).map_err(|e| e.to_string())?;
            created.push(name.to_owned());
            if !parent.is_empty() {
                profile
                    .set_parent(name, Some(&parent))
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        for name in names {
            ensure(profile, name, &[], names, tree, notes, created)?;
        }
        if !created.is_empty() {
            notes.push(format!(
                "Added these modes to the profile: {}.",
                created.join(", ")
            ));
        }
        Ok(())
    }

    /// `_apply_wires`: replaces the device's wires and actions in each ticked mode with
    /// the pack's. Returns the notes and what Restore Import needs. All or nothing: when a
    /// step fails, everything it made or replaced is put back as it was (08 S79).
    #[allow(clippy::too_many_arguments)]
    fn apply_wires(
        &self,
        plan: &Plan,
        tree: &Tree,
        target_guid: &str,
        target_name: &str,
        moves: &RefMoves,
        create_logical: bool,
        profile: Option<&mut ProfileModel>,
        id_moves: &[(String, String)],
    ) -> (Vec<String>, Option<WiresUndo>) {
        if plan.modes.is_empty() {
            return (Vec::new(), None);
        }
        if target_guid.is_empty() {
            return (
                vec!["The actions weren't imported because this device has no device id.".into()],
                None,
            );
        }
        let Some(profile) = profile else {
            return (
                vec!["The actions weren't imported because no profile is open. Open a profile first if you \
                     want them."
                    .into()],
                None,
            );
        };
        let Some(uid) = parse_guid(target_guid) else {
            return (
                vec!["The actions weren't imported because this device has no device id.".into()],
                None,
            );
        };
        let (plan, tree) = match_modes(profile, plan, tree);
        let mut undo = WiresUndo {
            uid,
            ..WiresUndo::default()
        };
        let steps = WireSteps {
            plan: &plan,
            tree: &tree,
            target_name,
            moves,
            create_logical,
            id_moves,
        };
        match self.wire_steps(&steps, profile, &mut undo) {
            Ok(notes) => (notes, Some(undo)),
            Err(why) => {
                self.undo_wire_steps(profile, &undo);
                (vec![not_written(&why)], None)
            }
        }
    }

    /// The one way back for every step of [`Self::wire_steps`] that fails.
    fn undo_wire_steps(&self, profile: &mut ProfileModel, undo: &WiresUndo) {
        let _ = put_inputs_back(profile, &undo.uid, &undo.restore, &undo.added);
        for mode in undo.modes.iter().rev() {
            let _ = profile.delete_mode(mode);
        }
        for target in &undo.osc_targets {
            self.world.osc_target_remove(target);
        }
        for made in &undo.osc {
            self.world.osc_delete(made);
        }
        for made in &undo.logical {
            self.world.logical_remove(made);
        }
    }

    /// The steps of [`Self::apply_wires`]; `undo` has what each one made or replaced as soon
    /// as it did. Returns the notes.
    fn wire_steps(
        &self,
        steps: &WireSteps<'_>,
        profile: &mut ProfileModel,
        undo: &mut WiresUndo,
    ) -> Result<Vec<String>, String> {
        let plan = steps.plan;
        let target_name = steps.target_name;
        let uid = undo.uid.clone();
        let moved = moved_actions(plan, &uid, steps.moves);
        let mut later: Vec<String> = Vec::new();
        if !plan.missing_logical.is_empty() && steps.create_logical {
            let mut made_names: Vec<String> = Vec::new();
            for (kind, number, pack_uid) in &plan.missing_logical {
                let uid_arg = (!pack_uid.is_empty()).then_some(pack_uid.as_str());
                let input_type = InputType::from_name(kind).map_err(|e| e.to_string())?;
                let (made_uid, made_id) =
                    self.world.logical_create(input_type, *number, uid_arg)?;
                undo.logical.push(made_uid);
                made_names.push(format!("{} {made_id}", capitalize(kind)));
            }
            later.push(format!(
                "Added to the Logical Device: {}.",
                made_names.join(", ")
            ));
        } else if !plan.missing_logical.is_empty() {
            later.push(format!(
                "These actions send to Logical Device inputs that aren't here yet, so they do \
                 nothing until you add those inputs: {}.",
                plan.missing_logical
                    .iter()
                    .map(|(k, n, _)| format!("{} {n}", capitalize(k)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let mut added_osc: Vec<String> = Vec::new();
        for row in &plan.missing_osc {
            if let Some(made) = self.world.osc_create(row) {
                added_osc.push(first_text(&[
                    row.get("label"),
                    Some(&Value::from(made.as_str())),
                ]));
                undo.osc.push(made);
            }
        }
        if !added_osc.is_empty() {
            later.push(format!("Added to OSC: {}.", added_osc.join(", ")));
        }
        let mut added_targets: Vec<String> = Vec::new();
        for target in &plan.osc_targets {
            self.world.osc_target_add(target)?;
            undo.osc_targets.push(first_text(&[target.get("id")]));
            added_targets.push(first_text(&[target.get("name"), target.get("id")]));
        }
        if !added_targets.is_empty() {
            later.push(format!(
                "Added to OSC's targets: {}.",
                added_targets.join(", ")
            ));
        }
        let (osc_inputs, osc_left) =
            self.resolve_osc_inputs(&swap_ids(&plan.inputs, steps.id_moves));
        if !osc_left.is_empty() {
            later.push(format!(
                "These actions use OSC inputs that aren't here, so they were left out: {}.",
                osc_left.join(", ")
            ));
        }
        // From here the profile changes.
        self.ensure_modes(
            profile,
            &plan.modes,
            steps.tree,
            &mut later,
            &mut undo.modes,
        )?;
        let (removed, kept) = split_inputs(profile, &uid, &plan.modes);
        let shared = shared_actions(profile, &moved, &uid, &kept);
        let removed_keys: Vec<InputKey> = removed.into_iter().map(key_of).collect();
        let had = removed_keys
            .iter()
            .filter(|k| profile.input(k).is_some_and(|i| !i.bindings.is_empty()))
            .count();
        undo.restore = removed_keys
            .iter()
            .filter_map(|key| {
                profile
                    .input_snapshot_keeping_empty(key)
                    .map(|snapshot| InputBack {
                        key: key.clone(),
                        snapshot,
                    })
            })
            .collect();
        profile.drop_inputs(&uid, &removed_keys);
        // The shared ones are in the profile as they are: only the others are added.
        let fresh: Vec<String> = moved
            .into_iter()
            .filter(|block| block_id(block).is_none_or(|id| !shared.contains(&id)))
            .collect();
        let fresh = swap_ids(&fresh, steps.id_moves);
        undo.added = profile
            .add_inputs(&uid, &osc_inputs, &fresh, shared.is_empty())
            .map_err(|e| e.to_string())?;
        if !profile
            .document()
            .devices
            .iter()
            .any(|d| d.device_id == uid)
        {
            profile.remember_device(&uid, target_name);
        }
        let mut notes = vec![format!(
            "Replaced the actions of {target_name} in {}. {had} {} had actions there before. Save \
             the profile to keep the new ones.",
            plan.modes.join(", "),
            if had == 1 { "control" } else { "controls" }
        )];
        for mode in &plan.modes {
            let count = plan.count(mode);
            let noun = if count == 1 { "action" } else { "actions" };
            notes.push(format!("{mode}: {count} {noun} from the file."));
        }
        notes.extend(later);
        if !plan.left_out.is_empty() {
            notes.push(format!(
                "Left out actions for controls that {target_name} doesn't have: {}.",
                plan.left_out.join(", ")
            ));
        }
        notes.extend(self.not_here_notes(plan, &uid));
        if !undo.logical.is_empty() {
            if let Err(e) = self.world.logical_save() {
                notes.push(e);
            }
        }
        if !undo.osc.is_empty() {
            if let Err(e) = self.world.osc_save() {
                notes.push(e);
            }
        }
        Ok(notes)
    }

    /// What the imported actions use that isn't on this PC or in this profile.
    fn not_here_notes(&self, plan: &Plan, uid: &str) -> Vec<String> {
        let mut notes = Vec::new();
        let others = self.other_device_names(plan, uid);
        if !others.is_empty() {
            notes.push(format!("Uses another device: {}.", others.join(", ")));
        }
        // OSC inputs the file has no row for, or whose row OSC refused.
        let osc: Vec<String> = self
            .missing_osc(&[], &plan.actions, None)
            .iter()
            .map(|row| {
                let kind = capitalize(&row.get("type").map(py_str).unwrap_or_default());
                match row.get("id").and_then(py_int).unwrap_or(0) {
                    0 => format!("{kind} {}", first_text(&[row.get("uid")])),
                    number => format!("{kind} {number}"),
                }
            })
            .collect();
        if !osc.is_empty() {
            notes.push(format!(
                "These actions use OSC inputs that aren't here, so they do nothing until you \
                 add them: {}.",
                osc.join(", ")
            ));
        }
        if !plan.lost_osc_targets.is_empty() {
            notes.push(format!(
                "Send OSC goes to a target that isn't here, so it does nothing until you \
                 choose another: {}.",
                plan.lost_osc_targets.join(", ")
            ));
        }
        if !plan.wrong_modes.is_empty() {
            notes.push(format!(
                "Change Mode points to a mode that isn't in this profile: {}. Add that mode or choose \
                 another.",
                plan.wrong_modes.join(", ")
            ));
        }
        notes
    }
}

/// What [`PackImport::wire_steps`] works from.
struct WireSteps<'p> {
    plan: &'p Plan,
    tree: &'p Tree,
    target_name: &'p str,
    moves: &'p RefMoves,
    create_logical: bool,
    id_moves: &'p [(String, String)],
}

/// The plan's actions as they go onto device `uid`: the file's own device is that one now,
/// the outputs are where they were put, and the Send OSC targets are the ones here.
fn moved_actions(plan: &Plan, uid: &str, moves: &RefMoves) -> Vec<String> {
    let mut moves = moves.clone();
    if !plan.exported_guid.is_empty() {
        moves
            .sticks
            .insert(plan.exported_guid.clone(), uid.to_owned());
    }
    moves.osc_targets.clone_from(&plan.osc_target_moves);
    moved_blocks(&plan.actions, &moves)
}

/// The inputs an import of these modes onto device `uid` replaces, and all the others.
fn split_inputs<'p>(
    profile: &'p ProfileModel,
    uid: &str,
    modes: &[String],
) -> (Vec<&'p Input>, Vec<&'p Input>) {
    profile
        .inputs()
        .partition(|i| i.device_id == uid && modes.iter().any(|m| m == mode_or_default(i)))
}

/// The id of an action block, as the profile spells it.
fn block_id(block: &str) -> Option<String> {
    let node = parse_element(block).ok()?;
    node.attribute("id").map(normalize_uuid)
}

/// The file's actions that the device's `kept` inputs already use and that are the same in
/// the profile, with everything below them: the import shares them, as the file does. One
/// another device uses too is never shared: a change for one would change the other.
fn shared_actions(
    profile: &ProfileModel,
    blocks: &[String],
    uid: &str,
    kept: &[&Input],
) -> HashSet<String> {
    let used_by = |own: bool| -> HashSet<String> {
        let inputs = kept.iter().copied().filter(|i| (i.device_id == uid) == own);
        reachable(profile.library(), &roots_of(inputs))
            .into_iter()
            .map(normalize_uuid)
            .collect()
    };
    let (own, others) = (used_by(true), used_by(false));
    let mut in_file: HashSet<String> = HashSet::new();
    let mut shared: Vec<(String, &String)> = Vec::new();
    for block in blocks {
        let Ok(node) = parse_element(block) else {
            continue;
        };
        let Some(id) = node.attribute("id").map(normalize_uuid) else {
            continue;
        };
        let same = own.contains(&id)
            && !others.contains(&id)
            && profile.library().iter().any(|a| {
                a.attribute("id")
                    .is_some_and(|held| normalize_uuid(held) == id)
                    && *a == node
            });
        if same {
            shared.push((id.clone(), block));
        }
        in_file.insert(id);
    }
    loop {
        let ids: HashSet<String> = shared.iter().map(|(id, _)| id.clone()).collect();
        let before = shared.len();
        // An action with one below it that is not shared is not the same action.
        shared.retain(|(_, block)| {
            uuid_spans(block).into_iter().all(|(_, found)| {
                let id = normalize_uuid(found);
                !in_file.contains(&id) || ids.contains(&id)
            })
        });
        if shared.len() == before {
            return ids;
        }
    }
}

fn not_written(why: &str) -> String {
    format!("The actions weren't imported, and your profile is unchanged. {why}")
}

/// `_put_inputs_back`: the imported inputs go, the replaced ones come back, each under its
/// mode's name now (04 S44: a rename since the import is followed, as Undo does). An input
/// whose mode is gone is never put back (04 S48); the answer names those modes, once each.
pub fn put_inputs_back(
    profile: &mut ProfileModel,
    uid: &str,
    restore: &[InputBack],
    added: &[InputKey],
) -> Vec<String> {
    if !added.is_empty() {
        profile.drop_inputs(uid, added);
    }
    let mut left_out: Vec<String> = Vec::new();
    for back in restore {
        let mode = profile.mode_now_called(&back.key.mode);
        if !profile.mode_exists(&mode) {
            if !left_out.contains(&mode) {
                left_out.push(mode);
            }
            continue;
        }
        let key = InputKey {
            mode,
            ..back.key.clone()
        };
        let _ = profile.put_input(&key, Some(&back.snapshot), false);
    }
    left_out
}

// ---- merging a module file ---------------------------------------------------------

fn skeleton(name: &str, direction: &str, guid: &str) -> Doc {
    let mut claim = Doc::new();
    for key in ["buttons", "axes", "hats", "keys"] {
        claim.insert(key.into(), Value::Array(Vec::new()));
    }
    claim.insert("friendly".into(), Value::Object(Doc::new()));
    let mut doc = Doc::new();
    doc.insert("kind".into(), "control.hardware".into());
    doc.insert("device".into(), name.into());
    doc.insert("direction".into(), direction.into());
    doc.insert("claim".into(), Value::Object(claim));
    doc.insert("nodes".into(), Value::Array(Vec::new()));
    if !guid.is_empty() && !is_output_name(name) {
        doc.insert("boundName".into(), name.into());
        doc.insert("boundGuidLocal".into(), guid.into());
    }
    doc
}

fn ids_value(set: &BTreeSet<i64>) -> Value {
    Value::Array(set.iter().map(|n| Value::from(*n)).collect())
}

/// `_copy_names_onto_nodes`.
/// Python raises on a `hwId` that is not a number, and so does this (the import fails with
/// the exception's message).
fn copy_names_onto_nodes(nodes: &mut [Value], names: &Doc) -> Result<(), String> {
    for node in nodes.iter_mut() {
        if !node.is_object() {
            continue;
        }
        let kind = node.get("kind").map(py_str).unwrap_or_default();
        let word = friendly_kind(&kind);
        if !word.is_empty() {
            if let Some(raw) = node.get("hwId").filter(|v| !v.is_null()) {
                let n = py_int_strict(raw)?;
                let label = names
                    .get(&format!("{word}:{n}"))
                    .filter(|v| truthy(v))
                    .map(py_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !label.is_empty() {
                    node["friendly"] = label.into();
                }
            }
        }
        let snapshot = node.clone();
        if let Some(members) = node.get_mut("members").and_then(Value::as_array_mut) {
            for member in members.iter_mut() {
                if !member.is_object() {
                    continue;
                }
                let Some(raw) = member.get("hwId").filter(|v| !v.is_null()) else {
                    continue;
                };
                let n = py_int_strict(raw)?;
                let word = friendly_kind(member_kind(&snapshot, member));
                let label = names
                    .get(&format!("{word}:{n}"))
                    .filter(|v| truthy(v))
                    .map(py_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !label.is_empty() {
                    member["friendly"] = label.into();
                }
            }
        }
    }
    Ok(())
}

impl<'a> PackImport<'a> {
    fn is_kind(&self, guid: &str, kind: &str) -> bool {
        !guid.is_empty() && self.store.device_kind(guid, "") == kind
    }

    /// `_merge_module`: the module file after the ticked pieces replace what is here
    /// (checked controls are added, 08 Q3). `limits`: the controls the device has (None:
    /// not known); others are left out.
    #[allow(clippy::too_many_arguments)]
    pub fn merge_module(
        &self,
        existing: Option<&Doc>,
        incoming: &Doc,
        chosen: &HashSet<String>,
        prefix: &str,
        name: &str,
        guid: &str,
        limits: Option<&Controls>,
    ) -> Result<(Doc, Vec<String>), String> {
        let pack = dict_of(incoming.get("pack"));
        let exported = first_text(&[pack.get("exportedName")]);
        let exported = if exported.is_empty() {
            name.to_owned()
        } else {
            exported
        };
        let direction = doc_direction(incoming, &exported);
        let mut base = match existing {
            Some(doc) => doc.clone(),
            None => skeleton(name, direction, guid),
        };
        base.insert("kind".into(), "control.hardware".into());
        base.insert("device".into(), name.into());
        base.insert(
            "direction".into(),
            if direction == "dest" {
                "dest"
            } else {
                "source"
            }
            .into(),
        );
        if !guid.is_empty() && !is_output_name(name) {
            base.insert("boundName".into(), name.into());
            base.insert("boundGuidLocal".into(), guid.into());
        }
        let has = |piece: &str| chosen.contains(&format!("{prefix}{piece}"));
        let mut notes: Vec<String> = Vec::new();
        // `_claim(base)` is the file's own dict, or a detached one when the file has none.
        let attached = base.get("claim").is_some_and(Value::is_object);
        let mut claim = dict_of(base.get("claim"));
        for key in ["buttons", "axes", "hats", "keys"] {
            claim
                .entry(key.to_owned())
                .or_insert_with(|| Value::Array(Vec::new()));
        }
        claim
            .entry("friendly".to_owned())
            .or_insert_with(|| Value::Object(Doc::new()));
        let (mut buttons, mut axes, mut hats) = {
            let probe = {
                let mut d = Doc::new();
                d.insert("claim".into(), Value::Object(claim.clone()));
                d
            };
            checked_ids(&probe)
        };
        let (mut in_buttons, mut in_axes, mut in_hats) = checked_ids(incoming);
        if let (Some(limits), true) = (limits, has("checks")) {
            let allowed = |kind: &str, own: &BTreeSet<i64>| -> HashSet<i64> {
                match limits.get(kind) {
                    Some(set) => set.clone(),
                    None => own.iter().copied().collect(),
                }
            };
            let (hb, ha, hh) = (
                allowed("button", &in_buttons),
                allowed("axis", &in_axes),
                allowed("hat", &in_hats),
            );
            let mut left_out: Vec<String> = Vec::new();
            left_out.extend(
                in_buttons
                    .iter()
                    .filter(|n| !hb.contains(n))
                    .map(|n| format!("Button {n}")),
            );
            left_out.extend(
                in_axes
                    .iter()
                    .filter(|n| !ha.contains(n))
                    .map(|n| axis_name_in(incoming, *n)),
            );
            left_out.extend(
                in_hats
                    .iter()
                    .filter(|n| !hh.contains(n))
                    .map(|n| format!("Hat {n}")),
            );
            in_buttons.retain(|n| hb.contains(n));
            in_axes.retain(|n| ha.contains(n));
            in_hats.retain(|n| hh.contains(n));
            if !left_out.is_empty() {
                notes.push(format!(
                    "Left out controls that {name} doesn't have: {}.",
                    left_out.join(", ")
                ));
            }
        }
        if has("checks") {
            buttons.extend(in_buttons);
            axes.extend(in_axes);
            hats.extend(in_hats);
            // Keys are added to the ones here, in the order they have been saved in; a
            // Keyboard file saved with none ticked keeps that.
            let (mut keys, mut chosen_keys) = checked_keys(&{
                let mut d = Doc::new();
                d.insert("claim".into(), Value::Object(claim.clone()));
                d
            });
            let (in_keys, in_chosen) = checked_keys(incoming);
            for key in in_keys {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            chosen_keys = chosen_keys || in_chosen;
            claim.insert(
                "keys".into(),
                Value::Array(keys.into_iter().map(Value::from).collect()),
            );
            if chosen_keys {
                claim.insert("keysChosen".into(), true.into());
            }
        }
        claim.insert("buttons".into(), ids_value(&buttons));
        claim.insert("axes".into(), ids_value(&axes));
        claim.insert("hats".into(), ids_value(&hats));
        let incoming_names = dict_of(dict_of(incoming.get("claim")).get("friendly"));
        if has("names") {
            let mut written = 0;
            let mut skipped = 0;
            let friendly = claim
                .entry("friendly".to_owned())
                .or_insert_with(|| Value::Object(Doc::new()));
            if !friendly.is_object() {
                *friendly = Value::Object(Doc::new());
            }
            let friendly = friendly.as_object_mut().unwrap_or_else(|| unreachable!());
            for (kind, allowed) in [("button", &buttons), ("axis", &axes), ("hat", &hats)] {
                for (key, label) in &incoming_names {
                    let Some(rest) = key.strip_prefix(&format!("{kind}:")) else {
                        continue;
                    };
                    let Some(number) = py_int(&Value::String(rest.to_owned())) else {
                        continue;
                    };
                    if !allowed.contains(&number) {
                        skipped += 1;
                        continue;
                    }
                    friendly.insert(format!("{kind}:{number}"), label.clone());
                    written += 1;
                }
            }
            if self.is_kind(guid, "osc") {
                for (key, label) in &incoming_names {
                    if key.starts_with(OSC_NAME) {
                        friendly.insert(key.clone(), label.clone());
                        written += 1;
                    }
                }
            }
            for (key, label) in &incoming_names {
                if key.starts_with(KEY_NAME) {
                    friendly.insert(key.clone(), label.clone());
                    written += 1;
                }
            }
            if skipped > 0 {
                notes.push("Names for controls you didn't tick were left out.".into());
            }
            if written == 0 && skipped > 0 {
                notes.push(
                    "No names were imported, because none of their controls were ticked.".into(),
                );
            }
        }
        if has("calibration") {
            if let Some(incoming_cal) = incoming.get("calibration").and_then(Value::as_object) {
                let mut stored = dict_of(base.get("calibration"));
                let mut unusable: Vec<String> = Vec::new();
                let mut not_checked: Vec<String> = Vec::new();
                for (key, value) in incoming_cal {
                    let Some(number) = py_int(&Value::String(key.clone())) else {
                        continue;
                    };
                    if !axes.contains(&number) {
                        not_checked.push(axis_name_in(incoming, number));
                        continue;
                    }
                    if Curve::from_value(value).is_none() {
                        unusable.push(axis_name_in(incoming, number));
                        continue;
                    }
                    stored.insert(number.to_string(), value.clone());
                }
                if !not_checked.is_empty() {
                    notes.push(format!(
                        "Calibration for axes you didn't tick was left out: {}.",
                        not_checked.join(", ")
                    ));
                }
                if !unusable.is_empty() {
                    notes.push(format!(
                        "Calibration that can't be used was left out: {}.",
                        unusable.join(", ")
                    ));
                }
                base.insert("calibration".into(), Value::Object(stored));
            }
        }
        if has("view") {
            if let Some(view) = incoming.get("view").filter(|v| v.is_object()) {
                base.insert("view".into(), view.clone());
                let mut missing: BTreeSet<i64> = BTreeSet::new();
                for key in ["padAX", "padAY", "padBX", "padBY"] {
                    let Some(number) = view.get(key).and_then(py_int) else {
                        continue;
                    };
                    if number != 0 && !axes.contains(&number) {
                        missing.insert(number);
                    }
                }
                if let Some(meters) = view
                    .get("meters")
                    .filter(|v| truthy(v))
                    .and_then(Value::as_array)
                {
                    for item in meters {
                        let Some(number) = py_int(item) else { continue };
                        if number != 0 && !axes.contains(&number) {
                            missing.insert(number);
                        }
                    }
                }
                if !missing.is_empty() {
                    let noun = if missing.len() == 1 {
                        "that axis"
                    } else {
                        "those axes"
                    };
                    notes.push(format!(
                        "The Output View Appearance uses {}, but you didn't tick {noun}.",
                        missing
                            .into_iter()
                            .map(|n| axis_name_in(incoming, n))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
        }
        if has("groups") {
            if let Some(layout) = incoming.get(LAYOUT_KEY).filter(|v| v.is_object()) {
                base.insert(LAYOUT_KEY.into(), normalize_layout(layout));
            }
        }
        let in_image = device_image_ref(incoming);
        if has("image") && !in_image.is_empty() {
            base.insert(DEVICE_IMAGE_KEY.into(), in_image.into());
        }
        let every: Vec<Value> = base
            .get("nodes")
            .and_then(Value::as_array)
            .map(|n| n.iter().filter(|v| v.is_object()).cloned().collect())
            .unwrap_or_default();
        let (base_bg, mut nodes): (Vec<Value>, Vec<Value>) =
            every.into_iter().partition(is_background);
        let copied: Vec<Value> = incoming
            .get("nodes")
            .and_then(Value::as_array)
            .map(|n| n.iter().filter(|v| v.is_object()).cloned().collect())
            .unwrap_or_default();
        let (mut in_bg, mut incoming_nodes): (Vec<Value>, Vec<Value>) =
            copied.into_iter().partition(is_background);
        if has("layout") {
            let mut missing_picture = false;
            for node in incoming_nodes.iter_mut().chain(in_bg.iter_mut()) {
                if !is_picture(node) {
                    continue;
                }
                let arc = path_name(&node.get("src").map(py_str).unwrap_or_default());
                if !arc.is_empty() && !chosen.contains(&format!("pic:{arc}")) {
                    missing_picture = true;
                    if let Some(map) = node.as_object_mut() {
                        map.shift_remove("src");
                        map.shift_remove("srcUrl");
                        map.shift_remove("lookUrl");
                    }
                }
            }
            if missing_picture {
                notes.push(
                    "The map uses an image you didn't tick, so the image was left out.".into(),
                );
            }
            let mut covered: BTreeSet<(String, i64)> = BTreeSet::new();
            let mut incoming_ids: Vec<Value> = Vec::new();
            for node in &incoming_nodes {
                covered.extend(node_controls(node));
                if let Some(id) = node.get("id").filter(|v| truthy(v)) {
                    incoming_ids.push(id.clone());
                }
            }
            let mut consumed = false;
            let mut merged_nodes: Vec<Value> = Vec::new();
            for node in nodes {
                let same_id = node.get("id").is_some_and(|id| incoming_ids.contains(id));
                let overlaps = node_controls(&node).intersection(&covered).next().is_some();
                if same_id || overlaps {
                    if !consumed {
                        merged_nodes.extend(incoming_nodes.iter().cloned());
                        consumed = true;
                    }
                    continue;
                }
                merged_nodes.push(node);
            }
            if !consumed {
                merged_nodes.extend(incoming_nodes.iter().cloned());
            }
            nodes = merged_nodes;
        }
        let mut all: Vec<Value> = if has("layout") && !in_bg.is_empty() {
            in_bg
        } else {
            base_bg
        };
        all.extend(nodes);
        let mut nodes = all;
        if has("names") && has("layout") {
            copy_names_onto_nodes(&mut nodes, &dict_of(claim.get("friendly")))?;
        }
        base.insert("nodes".into(), Value::Array(nodes));
        let in_ui = dict_of(incoming.get("ui"));
        for (row, keys) in [("mapview", &MAP_VIEW_KEYS[..]), ("print", &PRINT_KEYS[..])] {
            if !has(row) || !keys.iter().any(|k| in_ui.contains_key(*k)) {
                continue;
            }
            let mut ui = dict_of(base.get("ui"));
            for key in keys {
                match in_ui.get(*key) {
                    Some(v) => {
                        ui.insert((*key).to_owned(), v.clone());
                    }
                    None => {
                        ui.shift_remove(*key);
                    }
                }
            }
            base.insert("ui".into(), Value::Object(ui));
        }
        if has("logical") && self.is_kind(guid, "logical_device") {
            if let Some(layout) = incoming.get(LOGICAL_KEY).filter(|v| v.is_object()) {
                base.insert(LOGICAL_KEY.into(), layout.clone());
            }
        }
        if has("osc") && self.is_kind(guid, "osc") {
            for key in OSC_KEYS {
                if let Some(v) = incoming.get(key) {
                    base.insert(key.into(), v.clone());
                }
            }
        }
        if attached {
            base.insert("claim".into(), Value::Object(claim));
        }
        base.shift_remove("pack");
        Ok((base, notes))
    }
}

// ---- writing files ------------------------------------------------------------------

impl<'a> PackImport<'a> {
    /// `store.unique_archive(path, stem)`: a free `<folder>/imported/<stem> <stamp>.json`.
    fn unique_archive(&self, folder: &Path, stem: &str) -> PathBuf {
        let stamp = self.store.archive_stamp();
        let base = folder.join(IMPORTED);
        let mut found = base.join(format!("{stem} {stamp}.json"));
        let mut number = 2;
        while found.exists() {
            found = base.join(format!("{stem} {stamp}_{number}.json"));
            number += 1;
        }
        found
    }

    /// `_write_module`: writes one module file, keeping the previous one in its device
    /// folder's `imported/`. Returns the backup's name ("" for a new file).
    fn write_module(
        &self,
        dest: &Path,
        merged: &Doc,
        record: &mut Vec<Written>,
    ) -> io::Result<String> {
        let previous = if dest.is_file() {
            Some(std::fs::read(dest)?)
        } else {
            None
        };
        let mut backup_name = String::new();
        if let Some(previous) = &previous {
            let folder = dest.parent().unwrap_or_else(|| Path::new(""));
            let backup = self.unique_archive(folder, "module");
            self.store.replace(&backup, previous, WHO, false)?;
            backup_name = backup
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        record.push((dest.to_path_buf(), previous));
        self.store
            .replace(dest, module_text(merged).as_bytes(), WHO, false)?;
        Ok(backup_name)
    }

    /// `_write_pictures`: writes the ticked pictures the doc names into the device
    /// folder's `pictures/`, and points the doc's refs at them. An image here with the same
    /// name and other bytes is never replaced: the incoming one gets a free name
    /// ("name (2).png"), so the chips that use the image here keep it. The same image again
    /// is not written twice.
    fn write_pictures(
        &self,
        base: &Path,
        files: &Pictures,
        chosen: &HashSet<String>,
        doc: &mut Doc,
        record: &mut Vec<Written>,
        image: bool,
    ) -> io::Result<BTreeMap<String, String>> {
        let mut written: BTreeMap<String, String> = BTreeMap::new();
        let (targets, image_arc) = picture_targets(base, files, chosen, doc, image);
        let mut taken: HashSet<PathBuf> = targets.iter().map(|(_, d)| d.clone()).collect();
        for (arc, dest) in &targets {
            let Some(data) = files.get(arc) else {
                continue;
            };
            let mut at = dest.clone();
            if dest.is_file() {
                if std::fs::read(dest)? == *data {
                    written.insert(arc.clone(), file_name_of(dest));
                    continue;
                }
                at = free_picture_path(dest, &taken);
                taken.insert(at.clone());
            }
            record.push((at.clone(), None));
            self.store.put_picture_at(&at, data)?;
            written.insert(arc.clone(), file_name_of(&at));
        }
        point_pictures_at(doc, &written, &image_arc);
        self.take_device_photo(base, files, doc, record)?;
        Ok(written)
    }

    /// Whether Import onto the existing device `target` would change nothing, on the device
    /// or in the profile (08 S116). The module file, the pictures and the output modules are
    /// worked out as the import works them out and compared with the files; the wires are
    /// worked out by the import's own `apply_wires` on a copy of the profile, and the copy's
    /// text is compared with the profile's. What can't be compared for certain counts as a
    /// change: Logical Device or OSC inputs the import would create, a profile that isn't
    /// open, a file that is damaged or missing, and any wire the import would give a new id.
    #[allow(clippy::too_many_arguments)]
    pub fn changes_nothing(
        &self,
        loaded: &Loaded,
        target: &str,
        target_guid: &str,
        guid: &str,
        selection: &Selection,
        chosen: &HashSet<String>,
        plan: &Plan,
        limits: Option<&Controls>,
        profile: Option<&ProfileModel>,
    ) -> bool {
        let doc = &loaded.doc;
        let touches_input = INPUT_KEYS.iter().any(|k| chosen.contains(*k))
            || chosen
                .iter()
                .any(|i| i.starts_with("pic:") && picture_is_input(i, doc));
        let wires = !plan.modes.is_empty();
        let outputs = loaded.outputs.iter().any(|o| {
            let prefix = format!("out:{}.", self.output_slug(o));
            chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, o))
            })
        });
        if !touches_input && !wires && !outputs {
            return false;
        }
        let tree = tree_of(&loaded.wires);
        let mut id_moves: Vec<(String, String)> = Vec::new();
        if wires {
            let Some(profile) = profile else {
                return false;
            };
            // The window names the device by its name alone when it wasn't opened from a card:
            // `guid` is then the one the store found, as for the import itself.
            // Logical Device inputs are made only when "Create missing" is ticked: with it off
            // the import leaves them alone, so they are no change. OSC's are always added.
            if guid.is_empty()
                || (selection.create_logical && !plan.missing_logical.is_empty())
                || !plan.missing_osc.is_empty()
                || !plan.osc_targets.is_empty()
            {
                return false;
            }
            // A program the user linked by hand is a change.
            if !selection.links.is_empty() {
                return false;
            }
            // The unfinished actions an input uses come along, so the copy reads back whole.
            let Ok(mut copy) = ProfileModel::load(
                &profile.xml_text_keeping_unfinished(),
                None,
                &crate::profile_model::LoadContext::default(),
            ) else {
                return false;
            };
            // The user's own exported file names its programs and sounds another way than the
            // profile does: both sides are put in the same words first.
            let words = self.same_words(loaded, plan, profile);
            move_library(&mut copy, &words);
            let plan = &Plan {
                actions: moved_blocks(&plan.actions, &words),
                ..plan.clone()
            };
            let Some(before) = profile_parts(&copy) else {
                return false;
            };
            let moves = output_moves(&loaded.outputs, &selection.outputs, &|n| {
                self.store.folder_name_for(n)
            });
            id_moves = self.action_id_moves(plan, &tree, guid, Some(&copy), &moves);
            if !id_moves.is_empty() {
                // An action id here is taken by an action that stays: a new id each time.
                return false;
            }
            let (_, undo) = self.apply_wires(
                plan,
                &tree,
                guid,
                target,
                &moves,
                false,
                Some(&mut copy),
                &id_moves,
            );
            if undo.is_none() || profile_parts(&copy).as_ref() != Some(&before) {
                return false;
            }
        }
        if touches_input {
            let arg_guid = if target_guid.is_empty() { "" } else { guid };
            let dest = self
                .store
                .module_file(target, &self.guid_by_name(target, arg_guid));
            if !self.store.damage_of(&dest).is_empty() {
                return false;
            }
            let incoming = feedback_moved(doc, &id_moves);
            if !self.module_matches(
                loaded, &incoming, &dest, chosen, "in.", target, guid, limits,
            ) {
                return false;
            }
        }
        for output in &loaded.outputs {
            let prefix = format!("out:{}.", self.output_slug(output));
            if !chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, output))
            }) {
                continue;
            }
            let slug = self.output_slug(output);
            let out_label = dict_of(output.get("pack"));
            let wanted_name = selection
                .outputs
                .get(&slug)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    first_text(&[out_label.get("exportedName"), output.get("device")])
                });
            let out_name = collapse(&wanted_name);
            if out_name.is_empty()
                || doc_direction(output, &out_name) != self.direction_for(&out_name)
            {
                return false;
            }
            let out_guid = self
                .store
                .match_known_device(&out_name, "")
                .map(|m| m.guid)
                .unwrap_or_default();
            let dest = self
                .store
                .module_file(&out_name, &self.guid_by_name(&out_name, ""));
            if !self.store.damage_of(&dest).is_empty() {
                return false;
            }
            let number = vjoy_number(&out_name);
            let out_limits = self.vjoy_limits(number);
            if !self.module_matches(
                loaded,
                output,
                &dest,
                chosen,
                &prefix,
                &out_name,
                &out_guid,
                out_limits.as_ref(),
            ) {
                return false;
            }
        }
        true
    }

    /// The output module's folder name in the file (its label's slug, else its device's).
    fn output_slug(&self, output: &Doc) -> String {
        let label = dict_of(output.get("pack"));
        let slug = first_text(&[label.get("slug")]);
        if slug.is_empty() {
            self.store
                .folder_name_for(&output.get("device").map(py_str).unwrap_or_default())
        } else {
            slug
        }
    }

    /// Whether the module file at `dest` already is what the import would write there from
    /// `incoming`: the merged module text and the pictures it writes, byte for byte.
    #[allow(clippy::too_many_arguments)]
    fn module_matches(
        &self,
        loaded: &Loaded,
        incoming: &Doc,
        dest: &Path,
        chosen: &HashSet<String>,
        prefix: &str,
        name: &str,
        guid: &str,
        limits: Option<&Controls>,
    ) -> bool {
        let Some(existing) = self.read_doc(dest) else {
            return false;
        };
        let Ok((mut merged, _)) = self.merge_module(
            Some(&existing),
            incoming,
            chosen,
            prefix,
            name,
            guid,
            limits,
        ) else {
            return false;
        };
        let base = dest.parent().unwrap_or_else(|| Path::new(""));
        let image = chosen.contains(&format!("{prefix}image"));
        let (targets, image_arc) = picture_targets(base, &loaded.files, chosen, &merged, image);
        let same_bytes = |path: &Path, data: &[u8]| std::fs::read(path).is_ok_and(|b| b == data);
        let mut written: BTreeMap<String, String> = BTreeMap::new();
        for (arc, at) in &targets {
            let Some(data) = loaded.files.get(arc) else {
                continue;
            };
            if !same_bytes(at, data) {
                return false;
            }
            written.insert(
                arc.clone(),
                at.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        }
        point_pictures_at(&mut merged, &written, &image_arc);
        // Only a photo the import would write counts (the same test `take_device_photo` uses).
        if let Some(data) = self.photo_to_write(base, &loaded.files, &merged) {
            if !same_bytes(&base.join(PICTURES).join(DEVICE_PHOTO), data) {
                return false;
            }
        }
        same_document(&existing, &merged)
    }

    /// The pack's device photo when the import writes it: there is one, a background is
    /// visible and the photo's key matches that background (08 S75). One test for the import
    /// and for "would change nothing", so the two always agree.
    fn photo_to_write<'f>(&self, base: &Path, files: &'f Pictures, doc: &Doc) -> Option<&'f [u8]> {
        let data = files.get(DEVICE_PHOTO).filter(|d| !d.is_empty())?;
        let visible = doc.get("nodes").and_then(Value::as_array).is_some_and(|n| {
            n.iter()
                .any(|v| is_background(v) && !v.get("hidden").is_some_and(truthy))
        });
        (visible && self.store.photo_key_matches(data, doc, base)).then_some(data.as_slice())
    }

    /// `_take_device_photo`: the pack's background picture goes in the device folder when
    /// it matches the background the import leaves (08 S75).
    fn take_device_photo(
        &self,
        base: &Path,
        files: &Pictures,
        doc: &Doc,
        record: &mut Vec<Written>,
    ) -> io::Result<()> {
        let Some(data) = self.photo_to_write(base, files, doc) else {
            return Ok(());
        };
        let dest = base.join(PICTURES).join(DEVICE_PHOTO);
        let previous = if dest.is_file() {
            Some(std::fs::read(&dest)?)
        } else {
            None
        };
        record.push((dest, previous));
        self.store.write_device_photo(base, data)
    }

    /// `_put_back`: puts files back as they were before a failed import wrote them.
    fn put_back(&self, files: &[Written]) {
        for (path, previous) in files.iter().rev() {
            let _ = match previous {
                None => self.store.delete_path(path),
                Some(bytes) => self.store.replace(path, bytes, WHO, true),
            };
            undo::drop_empty_sounds(path);
        }
    }
}

/// Whether the module file `existing` already holds what an import would write (`merged`):
/// the two documents are compared, not their text. The binding (this PC's own name and id of
/// the device, which no file carries), spaces in the device's name, what the merge only fills
/// in when the file lacks it (empty claim lists and names, empty calibration) and the order of
/// the claim's lists and of the keys are not a difference.
fn same_document(existing: &Doc, merged: &Doc) -> bool {
    fn tidy(doc: &Doc, like: &Doc) -> Doc {
        let mut out = doc.clone();
        for key in ["boundName", "boundGuidLocal"] {
            out.shift_remove(key);
        }
        if let Some(Value::String(name)) = out.get_mut("device") {
            *name = collapse(name);
        }
        let empty_object =
            |v: Option<&Value>| v.and_then(Value::as_object).is_some_and(Map::is_empty);
        if !like.contains_key("calibration") && empty_object(out.get("calibration")) {
            out.shift_remove("calibration");
        }
        let held = dict_of(like.get("claim"));
        if let Some(Value::Object(claim)) = out.get_mut("claim") {
            for key in ["buttons", "axes", "hats", "keys"] {
                let empty = claim
                    .get(key)
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty);
                if empty && !held.contains_key(key) {
                    claim.shift_remove(key);
                } else if let Some(Value::Array(items)) = claim.get_mut(key) {
                    items.sort_by_key(|v| py_int(v).unwrap_or(0));
                }
            }
            if !held.contains_key("friendly") && empty_object(claim.get("friendly")) {
                claim.shift_remove("friendly");
            }
        }
        out
    }
    tidy(existing, existing) == tidy(merged, existing)
}

/// What the profile's saved text would hold, order aside: its actions, its inputs and its
/// modes. The profile is written with its own writer and read again, so what is compared is
/// what Save and a later Load would give (white space, the actions no input uses, inputs
/// with no wires, the order a replaced device's inputs and actions come back in), not how
/// the elements were built in memory. None: the text doesn't read back.
fn profile_parts(profile: &ProfileModel) -> Option<(Vec<String>, Vec<String>, Vec<String>)> {
    let again = ProfileModel::load(
        &profile.xml_text_keeping_unfinished(),
        None,
        &crate::profile_model::LoadContext::default(),
    )
    .ok()?;
    let mut actions: Vec<String> = again.library().iter().map(et_tostring).collect();
    actions.sort();
    let mut inputs: Vec<String> = again.inputs().map(input_xml).collect();
    inputs.sort();
    let mut modes = again.mode_names();
    modes.sort();
    Some((actions, inputs, modes))
}

/// The pictures an import writes into a device folder: (name in the file, where it goes),
/// and the device image's name in the file ("" when it isn't taken).
fn picture_targets(
    base: &Path,
    files: &Pictures,
    chosen: &HashSet<String>,
    doc: &Doc,
    image: bool,
) -> (Vec<(String, PathBuf)>, String) {
    let folder = base.join(PICTURES);
    let mut wanted: HashSet<String> = chosen
        .iter()
        .filter_map(|i| i.strip_prefix("pic:").map(str::to_owned))
        .collect();
    let mut used: HashSet<String> = HashSet::new();
    let nodes = doc
        .get("nodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for node in nodes.iter().filter(|n| n.is_object()) {
        let name = path_name(&node.get("src").map(py_str).unwrap_or_default());
        if !name.is_empty() {
            used.insert(name);
        }
    }
    let image_arc = if image {
        path_name(&device_image_ref(doc))
    } else {
        String::new()
    };
    if !image_arc.is_empty() {
        wanted.insert(image_arc.clone());
        used.insert(image_arc.clone());
    }
    let mut out = Vec::new();
    for (arc, _) in files.iter() {
        if arc.replace('\\', "/").contains('/') {
            continue;
        }
        if !wanted.contains(arc) || !used.contains(arc) {
            continue;
        }
        out.push((arc.clone(), folder.join(safe_picture_name(arc, arc))));
    }
    (out, image_arc)
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A picture path next to `dest` that nothing uses: "name (2).png", "name (3).png"...
fn free_picture_path(dest: &Path, taken: &HashSet<PathBuf>) -> PathBuf {
    let name = file_name_of(dest);
    let (stem, ext) = (stem_of(&name).to_owned(), suffix_of(&name).to_owned());
    let mut number = 2;
    loop {
        let found = dest.with_file_name(format!("{stem} ({number}){ext}"));
        if !found.exists() && !taken.contains(&found) {
            return found;
        }
        number += 1;
    }
}

/// Points the map's chips and the device image at the pictures just written.
fn point_pictures_at(doc: &mut Doc, written: &BTreeMap<String, String>, image_arc: &str) {
    if let Some(nodes) = doc.get_mut("nodes").and_then(Value::as_array_mut) {
        for node in nodes.iter_mut().filter(|n| n.is_object()) {
            let key = path_name(&node.get("src").map(py_str).unwrap_or_default());
            if let Some(file) = written.get(&key) {
                node["src"] = picture_ref(file).into();
            }
        }
    }
    if let Some(file) = written.get(image_arc) {
        doc.insert(DEVICE_IMAGE_KEY.into(), picture_ref(file).into());
    }
}

fn picture_is_input(item: &str, doc: &Doc) -> bool {
    let arc = item.strip_prefix("pic:").unwrap_or("");
    doc.get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes.iter().any(|n| {
                n.is_object() && path_name(&n.get("src").map(py_str).unwrap_or_default()) == arc
            })
        })
}

fn damaged_text(path: &Path) -> String {
    format!(
        "Nothing was imported because the module file {} is damaged. To go on, choose \
         Start Fresh on the device's card. The program keeps the damaged file.",
        shown_path(path)
    )
}

impl<'a> PackImport<'a> {
    /// `apply_zip(path, target_name, selection, profile, record_undo=False, fresh,
    /// target_guid)` over the pack file's bytes. Imports the ticked pieces onto
    /// `target_name`; `profile` is the profile the wires go into (None: none is open).
    /// The caller records the undo from the answer's `files` and `wires`.
    pub fn apply_zip(
        &self,
        bytes: &[u8],
        target_name: &str,
        selection: &Selection,
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> ApplyOutcome {
        crate::trace_response::timed("pack.import", || {
            self.apply_zip_steps(bytes, target_name, selection, profile, fresh, target_guid)
        })
    }

    /// The device an import goes onto: its shown name, the id the caller gave (the
    /// selection's when not), and the id the store knows it by.
    fn resolve_target(
        &self,
        target_name: &str,
        target_guid: &str,
        selection: &Selection,
    ) -> (String, String, String) {
        let mut target = collapse(target_name);
        let target_guid = {
            let given = target_guid.trim();
            if given.is_empty() {
                selection.target_guid.trim().to_owned()
            } else {
                given.to_owned()
            }
        };
        let mut found = self.store.match_known_device(&target, &target_guid);
        if !target_guid.is_empty() {
            if found.is_none() {
                found = Some(KnownDevice {
                    name: target.clone(),
                    guid: target_guid.clone(),
                    connected: false,
                });
            }
            if let Some(m) = &found {
                // "<name> (N)" of a stick just given that folder stays (02 S13): the device
                // list may still hold the plain name.
                let numbered = crate::modules::numbered_name_of_folder(&target, &m.name);
                if !m.name.is_empty() && numbered.is_none() {
                    target = m.name.clone();
                }
            }
        }
        let guid = found.map(|m| m.guid).unwrap_or_default();
        (target, target_guid, guid)
    }

    /// Why this import is refused before anything is written ("" when it can go ahead):
    /// the profile is running and the wires would change it, or two outputs of the file
    /// would be put on one vJoy. The window's backend asks this before the autosave, so a
    /// refused import leaves nothing behind (no autosave, no History entry). `bytes` is the
    /// file; a file that can't be read gives "" (the import itself says why).
    pub fn refusal(
        &self,
        bytes: &[u8],
        target_name: &str,
        target_guid: &str,
        selection: &Selection,
        profile: Option<&ProfileModel>,
    ) -> String {
        if collapse(target_name).is_empty() {
            return String::new();
        }
        let Ok(loaded) = read_zip(bytes) else {
            return String::new();
        };
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        let (_, _, guid) = self.resolve_target(target_name, target_guid, selection);
        let limits = self.target_limits(&guid);
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        self.refusal_of(&loaded, &plan, selection, profile)
    }

    fn refusal_of(
        &self,
        loaded: &Loaded,
        plan: &Plan,
        selection: &Selection,
        profile: Option<&ProfileModel>,
    ) -> String {
        // The profile is not edited while a Run is going (04 S49).
        if let Some(open) = profile {
            if !plan.modes.is_empty() && open.refuse_edit() {
                return "The profile is running.".into();
            }
        }
        output_clash(&loaded.outputs, selection, &|n| {
            self.store.folder_name_for(n)
        })
    }

    /// `store.ensure_device_dir`, noting the folder when this call made it.
    fn ensure_dir_noting(
        &self,
        name: &str,
        guid: &str,
        made: &mut Vec<PathBuf>,
    ) -> io::Result<PathBuf> {
        let there = self
            .store
            .module_file(name, guid)
            .parent()
            .is_some_and(Path::is_dir);
        let dir = self.store.ensure_device_dir(name, guid)?;
        if !there && dir.is_dir() {
            made.push(dir.clone());
        }
        Ok(dir)
    }

    /// Puts back what a failed import wrote and removes the folders it made.
    fn undo_writes(&self, files: &[Written], made: &[PathBuf]) {
        self.put_back(files);
        for dir in made.iter().rev() {
            undo::remove_made_dir(self.store, dir);
        }
    }

    fn apply_zip_steps(
        &self,
        bytes: &[u8],
        target_name: &str,
        selection: &Selection,
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        target_guid: &str,
    ) -> ApplyOutcome {
        if collapse(target_name).is_empty() {
            return ApplyOutcome::fail("Choose the device this file is for.");
        }
        let loaded = match read_zip(bytes) {
            Ok(l) => l,
            Err(e) => return ApplyOutcome::fail(e),
        };
        let doc = &loaded.doc;
        let newer = too_new(doc);
        if !newer.is_empty() {
            return ApplyOutcome::fail(newer);
        }
        let label = pack_label(doc);
        let exported = first_text(&[label.get("exportedName"), doc.get("device")])
            .trim()
            .to_owned();
        if exported.is_empty() {
            return ApplyOutcome::fail("This file has no device name, so it can't be imported.");
        }
        let (target, target_guid, guid) = self.resolve_target(target_name, target_guid, selection);
        let doc_dir = doc_direction(doc, &exported);
        if doc_dir != self.direction_of(&target, &target_guid) {
            return ApplyOutcome::fail(if doc_dir == "dest" {
                "This file is for a vJoy, so it can't be imported onto a stick."
            } else {
                "This file is for a stick, so it can't be imported onto a vJoy."
            });
        }
        let chosen: HashSet<String> = selection.items.iter().cloned().collect();
        if chosen.is_empty() {
            return ApplyOutcome::fail("Tick at least one piece to import.");
        }
        let folder_name = |n: &str| self.store.folder_name_for(n);
        let mut moves = output_moves(&loaded.outputs, &selection.outputs, &folder_name);
        let limits = self.target_limits(&guid);
        let tree = tree_of(&loaded.wires);
        let arg_guid = if target_guid.is_empty() {
            ""
        } else {
            guid.as_str()
        };
        let (id_moves, sounds) = {
            let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
            let why = self.refusal_of(&loaded, &plan, selection, profile.as_deref());
            if !why.is_empty() {
                return ApplyOutcome::fail(why);
            }
            // Only actions that go in bring their sounds.
            let sounds = if profile.is_some() && parse_guid(&guid).is_some() {
                let module = self
                    .store
                    .module_file(&target, &self.guid_by_name(&target, arg_guid));
                let dir = module.parent().unwrap_or_else(|| Path::new(""));
                self.plan_sounds(&loaded, &plan, dir, &target, &guid)
            } else {
                SoundPlan::default()
            };
            // A program or a profile waits until the user links it, also when the same path is
            // here (08 S137).
            moves.files = FileMoves {
                sounds: sounds.paths.clone(),
                hide: None,
                unlink: !selection.keep_links,
                linked: selection.links.clone(),
            };
            let ids = self.action_id_moves(&plan, &tree, &guid, profile.as_deref(), &moves);
            (ids, sounds)
        };
        let mut notes: Vec<String> = Vec::new();
        let mut files: Vec<Written> = Vec::new();
        let mut made_dirs: Vec<PathBuf> = Vec::new();
        let touches_input = INPUT_KEYS.iter().any(|k| chosen.contains(*k))
            || chosen
                .iter()
                .any(|i| i.starts_with("pic:") && picture_is_input(i, doc));
        // Everything is merged first: a merge that fails stops the import before a file is
        // written.
        let mut main_merge: Option<(Doc, Vec<String>)> = None;
        if touches_input {
            let dest = self
                .store
                .module_file(&target, &self.guid_by_name(&target, arg_guid));
            if !self.store.damage_of(&dest).is_empty() {
                return ApplyOutcome::fail(damaged_text(&dest));
            }
            let existing = if fresh { None } else { self.read_doc(&dest) };
            let incoming = feedback_moved(doc, &id_moves);
            match self.merge_module(
                existing.as_ref(),
                &incoming,
                &chosen,
                "in.",
                &target,
                &guid,
                limits.as_ref(),
            ) {
                Ok(done) => main_merge = Some(done),
                Err(e) => return ApplyOutcome::fail(e),
            }
        }
        let mut jobs: Vec<OutputJob> = Vec::new();
        for output in &loaded.outputs {
            let out_label = dict_of(output.get("pack"));
            let slug = self.output_slug(output);
            let prefix = format!("out:{slug}.");
            if !chosen.iter().any(|i| {
                i.starts_with(&prefix) || (i.starts_with("pic:") && picture_is_input(i, output))
            }) {
                continue;
            }
            let wanted_name = selection
                .outputs
                .get(&slug)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    first_text(&[out_label.get("exportedName"), output.get("device")])
                });
            let out_name = collapse(&wanted_name);
            let number = vjoy_number(&out_name);
            if out_name.is_empty() {
                jobs.push(OutputJob::Skipped {
                    note: "An output module in the file has no name, so it was skipped.".into(),
                    name: out_name,
                    number,
                });
                continue;
            }
            if doc_direction(output, &out_name) != self.direction_for(&out_name) {
                jobs.push(OutputJob::Skipped {
                    note: format!(
                        "{out_name} was skipped because a stick and a vJoy can't share a file."
                    ),
                    name: out_name,
                    number,
                });
                continue;
            }
            let out_guid = self
                .store
                .match_known_device(&out_name, "")
                .map(|m| m.guid)
                .unwrap_or_default();
            let dest = self
                .store
                .module_file(&out_name, &self.guid_by_name(&out_name, ""));
            if !self.store.damage_of(&dest).is_empty() {
                jobs.push(OutputJob::Skipped {
                    note: format!(
                        "{out_name} was skipped because its module file {} is damaged. Choose \
                         Start Fresh… on its card first.",
                        shown_path(&dest)
                    ),
                    name: out_name,
                    number,
                });
                continue;
            }
            let existing = self.read_doc(&dest);
            let out_limits = self.vjoy_limits(number);
            let (merged, merged_notes) = match self.merge_module(
                existing.as_ref(),
                output,
                &chosen,
                &prefix,
                &out_name,
                &out_guid,
                out_limits.as_ref(),
            ) {
                Ok(done) => done,
                Err(e) => return ApplyOutcome::fail(e),
            };
            jobs.push(OutputJob::Write {
                name: out_name,
                guid: out_guid,
                number,
                prefix,
                merged,
                notes: merged_notes,
            });
        }
        if !sounds.new.is_empty() {
            let wrote = self
                .ensure_dir_noting(
                    &target,
                    &self.guid_by_name(&target, arg_guid),
                    &mut made_dirs,
                )
                .and_then(|base| self.write_sounds(&base, &loaded, &sounds, &mut files));
            if wrote.is_err() {
                self.undo_writes(&files, &made_dirs);
                return ApplyOutcome::fail(
                    "The sounds couldn't be written, so nothing was replaced. Check that no other \
                     program has them open, then try again.",
                );
            }
        }
        let sound_files = files.len();
        if let Some((mut merged, merged_notes)) = main_merge {
            let wrote = (|| -> io::Result<(PathBuf, String)> {
                let base = self.ensure_dir_noting(
                    &target,
                    &self.guid_by_name(&target, arg_guid),
                    &mut made_dirs,
                )?;
                let dest = base.join(crate::modules::MODULE_FILE);
                self.write_pictures(
                    &base,
                    &loaded.files,
                    &chosen,
                    &mut merged,
                    &mut files,
                    chosen.contains("in.image"),
                )?;
                let backup = self.write_module(&dest, &merged, &mut files)?;
                Ok((dest, backup))
            })();
            let (dest, backup_name) = match wrote {
                Ok(done) => done,
                Err(_) => {
                    // The pictures written for it go back too.
                    self.undo_writes(&files, &made_dirs);
                    return ApplyOutcome::fail(
                        "The module file or its images couldn't be written, so nothing was \
                         replaced. Check that no other program has them open, then try again.",
                    );
                }
            };
            notes.push(format!("Saved {} for {target}.", shown_path(&dest)));
            let folder_name = dest
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            notes.push(if backup_name.is_empty() {
                "A new file was created.".to_owned()
            } else {
                format!("The previous file was kept as {folder_name}\\imported\\{backup_name}.")
            });
            notes.extend(merged_notes);
        }
        // Outputs that were not written keep the wires off them.
        let mut unwritten: Vec<(String, i64)> = Vec::new();
        for job in jobs {
            match job {
                OutputJob::Skipped { note, name, number } => {
                    notes.push(note);
                    unwritten.push((name, number));
                }
                OutputJob::Write {
                    name,
                    guid: out_guid,
                    number,
                    prefix,
                    mut merged,
                    notes: merged_notes,
                } => {
                    let start = files.len();
                    let dirs_start = made_dirs.len();
                    let wrote = (|| -> io::Result<PathBuf> {
                        let out_base = self.ensure_dir_noting(
                            &name,
                            &self.guid_by_name(&name, &out_guid),
                            &mut made_dirs,
                        )?;
                        let dest = out_base.join(crate::modules::MODULE_FILE);
                        self.write_pictures(
                            &out_base,
                            &loaded.files,
                            &chosen,
                            &mut merged,
                            &mut files,
                            chosen.contains(&format!("{prefix}image")),
                        )?;
                        self.write_module(&dest, &merged, &mut files)?;
                        Ok(dest)
                    })();
                    match wrote {
                        Ok(dest) => {
                            notes.push(format!("Saved {} for {name}.", shown_path(&dest)));
                            notes.extend(merged_notes);
                        }
                        Err(_) => {
                            // Its pictures written so far go back, and a folder it made.
                            self.put_back(&files[start..]);
                            files.truncate(start);
                            for dir in made_dirs.drain(dirs_start..).rev() {
                                undo::remove_made_dir(self.store, &dir);
                            }
                            notes.push(format!(
                                "The file or images for {name} couldn't be written, so {name} \
                                 wasn't changed."
                            ));
                            unwritten.push((name, number));
                        }
                    }
                }
            }
        }
        let plan = self.plan_wires(&loaded, &chosen, limits.as_ref());
        for (name, number) in &unwritten {
            if *number != 0 && moves.vjoys.values().any(|new| new == number) {
                moves.vjoys.retain(|_, new| *new != *number);
                notes.push(format!(
                    "{name} wasn't written, so its actions stay on their own vJoy."
                ));
            }
        }
        let (mut wire_notes, wires_undo) = self.apply_wires(
            &plan,
            &tree,
            &guid,
            &target,
            &moves,
            selection.create_logical,
            profile,
            &id_moves,
        );
        if wires_undo.is_none() {
            // The actions didn't go in, so nothing plays their sounds.
            self.put_back(&files[..sound_files]);
            files.drain(..sound_files);
            made_dirs.retain(|dir| {
                undo::remove_made_dir(self.store, dir);
                dir.is_dir()
            });
        } else if !sounds.new.is_empty() {
            wire_notes.push(format!("Added to {target}'s sounds: {}.", sounds.added()));
        }
        let join = |parts: &[String]| parts.join("\n");
        let report = [join(&notes), join(&wire_notes)]
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        notes.extend(wire_notes);
        if notes.is_empty() {
            return ApplyOutcome::fail("Nothing in the file matches the pieces you ticked. Tick other pieces, then try again.");
        }
        if files.is_empty() && wires_undo.is_none() {
            // Nothing was written (an output that couldn't be, wires that weren't).
            self.undo_writes(&files, &made_dirs);
            return ApplyOutcome::fail(report);
        }
        // Files were written and the wires were not: the answer says so.
        let partial = !plan.modes.is_empty() && wires_undo.is_none();
        ApplyOutcome {
            ok: true,
            error: String::new(),
            device: target,
            report,
            files,
            wires: wires_undo,
            partial,
            made_dirs,
        }
    }
}

/// One output module of the file, merged and waiting to be written.
enum OutputJob {
    /// Not written, and why.
    Skipped {
        note: String,
        name: String,
        number: i64,
    },
    Write {
        name: String,
        guid: String,
        number: i64,
        prefix: String,
        merged: Doc,
        notes: Vec<String>,
    },
}

/// `_feedback_moved`: the pack's module file with its action_state feedback rows naming
/// the moved ids.
fn feedback_moved(doc: &Doc, moves: &[(String, String)]) -> Doc {
    if moves.is_empty() || !doc.get("feedback").is_some_and(Value::is_array) {
        return doc.clone();
    }
    let mut out = doc.clone();
    if let Some(rows) = out.get_mut("feedback").and_then(Value::as_array_mut) {
        for row in rows {
            let Some(source) = row.get_mut("source").and_then(Value::as_object_mut) else {
                continue;
            };
            if source.get("kind").and_then(Value::as_str) != Some("action_state") {
                continue;
            }
            let action = source
                .get("action")
                .map(py_str)
                .unwrap_or_default()
                .to_lowercase();
            if let Some((_, new)) = moves.iter().find(|(old, _)| *old == action) {
                source.insert("action".into(), new.clone().into());
            }
        }
    }
    out
}

// ---- the Library's port --------------------------------------------------------------

impl PackPort for PackImport<'_> {
    fn item_ids(&self, pack: &str) -> Result<PackIds, String> {
        item_ids(&self.load(pack)?)
    }

    fn readable(&self, pack: &str) -> Result<(), String> {
        self.load(pack).map(|_| ())
    }

    fn checked_ids(&self, pack: &str) -> Result<Controls, String> {
        let loaded = self.load(pack)?;
        let (b, a, h) = checked_ids(&loaded.doc);
        Ok(controls_of(&b, &a, &h))
    }

    fn axis_name(&self, pack: &str, number: i64) -> String {
        self.load(pack).map_or_else(
            |_| axis_name_in(&Doc::new(), number),
            |loaded| axis_name_in(&loaded.doc, number),
        )
    }

    fn plan_wires(
        &self,
        pack: &str,
        wires: &[String],
        limits: Option<&Controls>,
        onto: &Onto<'_>,
        profile: Option<&ProfileModel>,
    ) -> Result<WirePlan, String> {
        let bytes = std::fs::read(pack).map_err(|e| read_failure(&e, pack))?;
        let mut loaded = read_zip(&bytes)?;
        let chosen: HashSet<String> = wires.iter().cloned().collect();
        let mut plan = PackImport::plan_wires(self, &loaded, &chosen, limits);
        let outputs = output_uses(&plan.actions, onto.choices, self.world);
        // What it does here is said of the outputs it would send to.
        let put = Choices {
            outputs: outputs
                .iter()
                .map(|o| (o.name.clone(), o.to.clone()))
                .collect(),
            ..Choices::default()
        };
        if outputs.iter().any(|o| o.to != o.name) {
            loaded = read_zip(&put.on_outputs(bytes)?)?;
            plan = PackImport::plan_wires(self, &loaded, &chosen, limits);
        }
        let mut makes_modes: Vec<String> = Vec::new();
        if let Some(open) = profile {
            let (here, tree) = match_modes(open, &plan, &tree_of(&loaded.wires));
            for mode in &here.modes {
                // Its parents come with it (`ensure_modes`).
                let mut at = mode.clone();
                while !at.is_empty() && !open.mode_exists(&at) && !makes_modes.contains(&at) {
                    makes_modes.push(at.clone());
                    let parent = tree_get(&tree, &at).unwrap_or_default().to_owned();
                    if !here.modes.contains(&parent) && tree_get(&tree, &parent).is_none() {
                        break;
                    }
                    at = parent;
                }
            }
        }
        let labels = |rows: &[Doc], keys: [&str; 2]| -> Vec<String> {
            rows.iter()
                .map(|row| first_text(&keys.map(|key| row.get(key))))
                .collect()
        };
        Ok(WirePlan {
            facts: self.facts(&loaded, &plan, &onto.selection(wires)),
            outputs,
            makes_modes,
            osc_inputs: labels(&plan.missing_osc, ["label", "uid"]),
            osc_targets: labels(&plan.osc_targets, ["name", "id"]),
            other_devices: self.other_device_names(&plan, onto.guid),
            left_out: plan.left_out,
            modes: plan.modes,
            counts: plan.counts.into_iter().collect(),
            missing_logical: plan.missing_logical,
        })
    }

    fn device_limits(&self, guid: &str) -> Option<Controls> {
        self.target_limits(guid)
    }

    fn apply(
        &self,
        pack: &str,
        own: &str,
        items: &[String],
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        onto: &Onto<'_>,
    ) -> ApplyAnswer {
        let read = std::fs::read(pack)
            .map_err(|e| read_failure(&e, pack))
            .and_then(|bytes| onto.choices.on_outputs(bytes));
        let bytes = match read {
            Ok(b) => b,
            Err(error) => {
                return ApplyAnswer {
                    error,
                    ..ApplyAnswer::default()
                }
            }
        };
        let into = profile
            .as_deref()
            .and_then(ProfileModel::fpath)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let selection = onto.selection(items);
        let out = self.apply_zip(&bytes, own, &selection, profile, fresh, onto.guid);
        let made = Made::of(&out, &self.store.device_dir(own, onto.guid), &into);
        ApplyAnswer {
            ok: out.ok,
            error: out.error,
            report: out.report,
            made,
        }
    }

    fn used_by(&self, made: &Made, profile: &ProfileModel) -> BTreeSet<String> {
        made.used_by(profile, self.world)
    }

    fn take_back(&self, made: &Made, used: &BTreeSet<String>) -> TakenBack {
        made.take_back(used, self.store, self.world)
    }
}

mod describe;
mod export;
mod facts;
mod new_device;
mod sounds;
mod undo;
pub mod xml_error;

use sounds::SoundPlan;

pub(crate) use describe::{
    base_name, calibration_text, groups_lines, logical_lines, mouse_word, osc_lines, view_lines,
};
pub use describe::{driver_notes, history_module_text, needs};
pub use export::{pack_mode_inputs, pack_modes, ExportInfo, ExportPlan, ExportWorld, PackExport};
pub(crate) use facts::{and_list, named};
pub use facts::{Facts, LinkFact};
pub use new_device::{ImportDevice, ImportPieces, ModulePiece};
pub use undo::{has_actions, ImportUndo, LastImport, UndoOutcome};

#[cfg(test)]
mod library_port_tests;
#[cfg(test)]
mod share_in_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod xi_fix_x1_tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn key_label_reads_python_int() {
        assert_eq!(NoWorld.key_label("1_0"), "Key 10");
        assert_eq!(NoWorld.key_label("\u{ff17}"), "Key 7");
    }
}
