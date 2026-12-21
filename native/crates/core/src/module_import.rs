// SPDX-License-Identifier: GPL-3.0-only

//! Module Setup's "Import from" and Start Fresh (`gremlin/modules/store.py`: `import_choices`,
//! `resolve_import_source`, `file_direction`, `filter_nodes`, `prepare_imported_doc`,
//! `import_file`, `can_undo_file_import`, `drop_file_import_undo`, `undo_file_import`,
//! `unique_archive`, `move_aside`): the module store's import and undo half ([`ModuleImport`],
//! 03 S59). Its Undo records are kept by the one Undo Import owner, [`crate::import_undo`]
//! (08 gap #22). What the program owns (the module store's writer, the folders, the connected
//! devices) is reached through [`ImportEnv`]. GAP-IMPORT: the store's import and undo half.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::dest_text::claim_ids;
use crate::device_class::{can_kind, Can};
use crate::device_pack::Written;
use crate::import_undo::{ImportUndo, ModuleFiles, ModuleUndone};
use crate::module_file_io;
use crate::module_pictures::{local_path, module_file_in, PICTURES};
use crate::modules::{module_direction, Direction, MODULE_FILE, RESERVED};
use crate::owners::Doc;
use crate::pyfloat::python_int;
use crate::pyjson::{dumps, Style};
use crate::sync::lock;

use crate::json_value::to_int as py_int;

/// `store.IMPORTED`: the folder a device keeps its previous files in.
pub const IMPORTED: &str = "imported";

/// The buttons, axes and hats a connected device reports (`store.connected_input_ids`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Limits {
    pub buttons: BTreeSet<i64>,
    pub axes: BTreeSet<i64>,
    pub hats: BTreeSet<i64>,
}

/// What the program owns that an import reads or writes.
pub trait ImportEnv {
    /// `store.module_files()`: every device's module file, by folder name.
    fn module_files(&self) -> Vec<PathBuf>;
    /// `store.device_dir(name, guid)`.
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf;
    /// `store.module_file(name, guid)`.
    fn module_file(&self, name: &str, guid: &str) -> PathBuf;
    /// `store._named_dir(name)`: the existing device folder called `name` (case ignored).
    fn named_dir(&self, name: &str) -> Option<PathBuf>;
    /// `store.ensure_device_dir(name, guid)`.
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf>;
    /// `registry.read_doc(path)`: None when the file can't be read as a module document.
    fn read_doc(&self, path: &Path) -> Option<Doc>;
    /// `store.replace(path, data, who, force=force)`; a damaged module file is an `Err`.
    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()>;
    /// `store.delete_path(path, who)`.
    fn delete_path(&self, path: &Path, who: &str) -> io::Result<()>;
    /// `store.copy_pictures(src_dir, refs, dest_dir)`: `{old ref: new ref}`.
    fn copy_pictures(
        &self,
        src_dir: &Path,
        refs: &[String],
        dest_dir: &Path,
    ) -> io::Result<BTreeMap<String, String>>;
    /// `store.named_refs(doc)`.
    fn named_refs(&self, doc: &Value) -> BTreeSet<String>;
    /// `store.connected_input_ids(guid)`: the whole control list of the device: what Windows
    /// lists while it is plugged in, else the owner's complete stored list (03 S151). None: not
    /// plugged in and only the ticked controls are known, or nothing is.
    fn connected_limits(&self, guid: &str) -> Option<Limits>;
    /// `device_class::device_kind(guid, name)`: "keyboard", "logical_device", ... or "".
    fn device_kind(&self, guid: &str, name: &str) -> String;
    /// `store.archive_stamp()`.
    fn archive_stamp(&self) -> String;
    /// `time.strftime('%Y%m%d-%H%M%S')` for the name of a file Start Fresh sets aside.
    fn bad_stamp(&self) -> String;
    /// `store.move_aside_path(path)` with the stamp: the module file at `path` moved to
    /// `<name>.bad-<stamp>`, kept by History; the copy's path.
    fn move_aside_path(&self, path: &Path, stamp: &str) -> io::Result<PathBuf>;
    /// `registry.trace(action, window, function, path, result)`.
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str);
    /// The device folder with this id now (its `device.json`): Undo finds a folder renamed
    /// since the import (08 gap #22, question 38 a). None: not known.
    fn dir_of_id(&self, _key: &str) -> Option<PathBuf> {
        None
    }
    /// The device folders changed (Undo removed a folder the import made).
    fn dirs_changed(&self) {}
    /// The folder of the device with this id is gone (Undo removed it).
    fn folder_gone(&self, _key: &str) {}
}

// ---- pure rules ---------------------------------------------------------------------------

/// `_hid(node)`: the node's `hwId` when it is a positive number.
fn hid_of(node: &Map<String, Value>) -> Option<i64> {
    py_int(node.get("hwId")?).filter(|n| *n > 0)
}

/// `str(value or "")` for the text fields of a node.
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(false)) => String::new(),
        Some(other) => crate::py_repr::value_str(other),
    }
}

/// `is_background(node)`: a map layer on the background plane.
pub fn is_background(node: &Value) -> bool {
    node.get("plane").and_then(Value::as_str) == Some("background")
}

/// `member_kind(node, member)`: the kind of one chip in a group.
pub fn member_kind(node: &Map<String, Value>, member: &Map<String, Value>) -> &'static str {
    let own = text_of(member.get("kind")).trim().to_lowercase();
    if own == "axis" {
        return "axis";
    }
    if own == "hat" {
        return "hat";
    }
    if own == "btn" || own == "button" {
        return "btn";
    }
    if text_of(node.get("kind")) == "axis_stack" {
        "axis"
    } else {
        "btn"
    }
}

/// `filter_nodes(nodes, buttons, axes, hats, keys)`: the device map nodes whose control is in
/// these sets (groups keep the members that are); nodes of no control are kept.
pub fn filter_nodes(
    nodes: &[Value],
    buttons: &BTreeSet<i64>,
    axes: &BTreeSet<i64>,
    hats: &BTreeSet<i64>,
    keys: &BTreeSet<i64>,
) -> Vec<Value> {
    let mut kept = Vec::new();
    for node in nodes {
        let Some(map) = node.as_object() else {
            continue;
        };
        let kind = text_of(map.get("kind"));
        if kind == "stack" || kind == "axis_stack" {
            let mut members = Vec::new();
            if let Some(Value::Array(listed)) = map.get("members") {
                for member in listed {
                    let Some(m) = member.as_object() else {
                        continue;
                    };
                    let want = match member_kind(map, m) {
                        "axis" => axes,
                        "hat" => hats,
                        _ => buttons,
                    };
                    if let Some(hid) = hid_of(m) {
                        if !want.contains(&hid) {
                            continue;
                        }
                    }
                    members.push(member.clone());
                }
            }
            if members.is_empty() {
                continue;
            }
            let mut copied = map.clone();
            copied.insert("members".into(), Value::Array(members));
            kept.push(Value::Object(copied));
            continue;
        }
        let hid = hid_of(map);
        let pool = match kind.as_str() {
            "btn" | "button" => Some(buttons),
            "axis" => Some(axes),
            "hat" => Some(hats),
            "key" => Some(keys),
            _ => None,
        };
        if let Some(pool) = pool {
            if hid.is_some_and(|h| pool.contains(&h)) {
                kept.push(node.clone());
            }
            continue;
        }
        if hid.is_none() {
            kept.push(node.clone());
        }
    }
    kept
}

/// `re.fullmatch(r"[0-9a-f]{32}", raw)`.
fn is_osc_uid(raw: &str) -> bool {
    raw.len() == 32
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `_filter_friendly`: the names of the controls that were kept.
fn filter_friendly(
    friendly: &Map<String, Value>,
    buttons: &BTreeSet<i64>,
    axes: &BTreeSet<i64>,
    hats: &BTreeSet<i64>,
    keys: &BTreeSet<i64>,
) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, value) in friendly {
        let (kind, raw) = match key.split_once(':') {
            Some((k, r)) => (k, r),
            None => (key.as_str(), ""),
        };
        if kind == "osc" && is_osc_uid(raw) {
            // OSC's names are kept by input uid (D-09-OSC-FILE).
            out.insert(key.clone(), value.clone());
            continue;
        }
        let Some(hid) = python_int(raw) else {
            continue;
        };
        let pool = match kind {
            "button" => buttons,
            "axis" => axes,
            "hat" => hats,
            "key" => keys,
            _ => continue,
        };
        if pool.contains(&hid) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// `_left_out_text(labels)`.
fn left_out_text(labels: &[String]) -> String {
    match labels {
        [] => String::new(),
        [one] => format!(" {one} wasn't copied. This device doesn't have {one}."),
        _ => {
            let n = labels.len();
            format!(
                " {} and {} weren't copied. This device doesn't have them.",
                labels[..n - 1].join(", "),
                labels[n - 1]
            )
        }
    }
}

/// `_numbers(items)`: the positive whole numbers of a list.
fn numbers(items: Option<&Value>) -> BTreeSet<i64> {
    match items {
        Some(Value::Array(list)) => list.iter().filter_map(py_int).filter(|n| *n > 0).collect(),
        _ => BTreeSet::new(),
    }
}

fn ids_of(claim: &Value, kind: &str) -> BTreeSet<i64> {
    claim_ids(claim, kind)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|n| i64::try_from(n).ok())
        .collect()
}

/// Every control a module file's claim names: what an import keeps when the device's own
/// list isn't known.
fn file_limits(doc: &Map<String, Value>) -> Limits {
    let claim = doc.get("claim").cloned().unwrap_or(Value::Null);
    Limits {
        buttons: ids_of(&claim, "button"),
        axes: ids_of(&claim, "axis"),
        hats: ids_of(&claim, "hat"),
    }
}

fn as_map(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    }
}

fn sorted(set: &BTreeSet<i64>) -> Value {
    Value::Array(set.iter().map(|n| Value::from(*n)).collect())
}

/// `prepare_imported_doc(doc, device_name, guid, direction, buttons, axes, hats, keep_keys=,
/// previous_background=)`: a module document copied onto this device: only the controls it
/// has, its own name and id; its device map keeps this device's background and takes the
/// file's foreground (03 S135). (The copy, what was left out.)
#[allow(clippy::too_many_arguments, reason = "Python's own signature")]
pub fn prepare_imported_doc(
    doc: &Map<String, Value>,
    device_name: &str,
    guid: &str,
    direction: &str,
    limits: &Limits,
    keep_keys: bool,
    previous_background: &[Value],
) -> (Map<String, Value>, String) {
    let claim = doc.get("claim").cloned().unwrap_or(Value::Null);
    let claim_map = as_map(doc.get("claim"));
    let source_keys = numbers(claim_map.get("keys"));
    let keys = if keep_keys {
        source_keys.clone()
    } else {
        BTreeSet::new()
    };
    let source_buttons = ids_of(&claim, "button");
    let source_axes = ids_of(&claim, "axis");
    let source_hats = ids_of(&claim, "hat");
    let kept_buttons: BTreeSet<i64> = source_buttons
        .intersection(&limits.buttons)
        .copied()
        .collect();
    let kept_axes: BTreeSet<i64> = source_axes.intersection(&limits.axes).copied().collect();
    let kept_hats: BTreeSet<i64> = source_hats.intersection(&limits.hats).copied().collect();
    let kept_keys: BTreeSet<i64> = source_keys.intersection(&keys).copied().collect();
    let mut payload = doc.clone();
    payload.insert("kind".into(), Value::from("control.hardware"));
    payload.insert("device".into(), Value::from(device_name));
    payload.insert(
        "direction".into(),
        Value::from(if direction == "dest" {
            "dest"
        } else {
            "source"
        }),
    );
    if guid.is_empty() {
        payload.shift_remove("boundGuidLocal");
        payload.shift_remove("boundName");
    } else {
        payload.insert("boundName".into(), Value::from(device_name));
        payload.insert("boundGuidLocal".into(), Value::from(guid));
    }
    let mut new_claim = Map::new();
    new_claim.insert("buttons".into(), sorted(&kept_buttons));
    new_claim.insert("axes".into(), sorted(&kept_axes));
    new_claim.insert("hats".into(), sorted(&kept_hats));
    new_claim.insert("keys".into(), sorted(&kept_keys));
    new_claim.insert(
        "friendly".into(),
        Value::Object(filter_friendly(
            &as_map(claim_map.get("friendly")),
            &kept_buttons,
            &kept_axes,
            &kept_hats,
            &kept_keys,
        )),
    );
    payload.insert("claim".into(), Value::Object(new_claim));
    let nodes: Vec<Value> = match payload.get("nodes") {
        Some(Value::Array(list)) => list.clone(),
        _ => Vec::new(),
    };
    let mut all: Vec<Value> = previous_background.to_vec();
    all.extend(
        filter_nodes(&nodes, &kept_buttons, &kept_axes, &kept_hats, &kept_keys)
            .into_iter()
            .filter(|n| !is_background(n)),
    );
    payload.insert("nodes".into(), Value::Array(all));
    if let Some(Value::Object(calibration)) = payload.get("calibration") {
        let mut kept_cal = Map::new();
        for (key, value) in calibration {
            let Some(number) = python_int(key) else {
                continue;
            };
            if kept_axes.contains(&number) {
                kept_cal.insert(number.to_string(), value.clone());
            }
        }
        payload.insert("calibration".into(), Value::Object(kept_cal));
    }
    if let Some(Value::Object(view)) = payload.get("view") {
        if let Some(Value::Array(meters)) = view.get("meters") {
            let mut kept_meters = Vec::new();
            for item in meters {
                match py_int(item) {
                    None => kept_meters.push(item.clone()),
                    Some(number) if number == 0 || kept_axes.contains(&number) => {
                        kept_meters.push(item.clone());
                    }
                    Some(_) => {}
                }
            }
            let mut view = view.clone();
            view.insert("meters".into(), Value::Array(kept_meters));
            payload.insert("view".into(), Value::Object(view));
        }
    }
    let mut left = Vec::new();
    left.extend(
        source_buttons
            .difference(&kept_buttons)
            .map(|n| format!("Button {n}")),
    );
    left.extend(
        source_axes
            .difference(&kept_axes)
            .map(|n| crate::references::axis_name_in(doc, *n)),
    );
    left.extend(
        source_hats
            .difference(&kept_hats)
            .map(|n| format!("Hat {n}")),
    );
    left.extend(
        source_keys
            .difference(&kept_keys)
            .map(|n| format!("Key {n}")),
    );
    (payload, left_out_text(&left))
}

fn count_phrase(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}

/// `_copied_sentence(buttons, axes, hats, keys)`.
fn copied_sentence(buttons: usize, axes: usize, hats: usize, keys: usize) -> String {
    let mut parts = Vec::new();
    if buttons > 0 {
        parts.push(count_phrase(buttons, "button", "buttons"));
    }
    if axes > 0 {
        parts.push(count_phrase(axes, "axis", "axes"));
    }
    if hats > 0 {
        parts.push(count_phrase(hats, "hat", "hats"));
    }
    if keys > 0 {
        parts.push(count_phrase(keys, "key", "keys"));
    }
    match parts.as_slice() {
        [] => "No buttons, axes, or hats were copied.".to_owned(),
        [one] => format!("Copied {one}."),
        [first @ .., last] => format!("Copied {}, and {last}.", first.join(", ")),
    }
}

/// `_rename_refs(doc, moved)` over the nodes: the picture references of the chips (nested),
/// by `moved {old ref: new ref}`.
fn rename_refs(value: &mut Value, moved: &BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            let src = text_of(map.get("src")).trim().to_owned();
            let is_image = map.get("shape").and_then(Value::as_str) == Some("image")
                || map.get("kind").and_then(Value::as_str) == Some("image");
            if is_image {
                if let Some(new) = moved.get(&src) {
                    map.insert("src".into(), Value::from(new.as_str()));
                }
            }
            for inner in map.values_mut() {
                rename_refs(inner, moved);
            }
        }
        Value::Array(list) => {
            for inner in list {
                rename_refs(inner, moved);
            }
        }
        _ => {}
    }
}

/// `file_direction(doc, path)`: the direction a file to import from is taken as. Every file is
/// `module.json`, so its own file name says nothing: its folder's name does.
pub fn file_direction(doc: &Map<String, Value>, path: &Path) -> Direction {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder_name = if name == MODULE_FILE {
        path.parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        path.file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    module_direction(doc, &folder_name, "")
}

/// `unique_archive(path, stem)`: a free `<device folder>/imported/<stem> <stamp>.json`.
pub fn unique_archive(env: &dyn ImportEnv, folder: &Path, stem: &str) -> PathBuf {
    let stamp = env.archive_stamp();
    let base = folder.join(IMPORTED);
    let mut found = base.join(format!("{stem} {stamp}.json"));
    let mut number = 2;
    while found.exists() {
        found = base.join(format!("{stem} {stamp}_{number}.json"));
        number += 1;
    }
    found
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    norm(a) == norm(b)
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `import_choices(device_name, guid)`: the device folders to import from: every folder with a
/// module file, by name; with a device named, its own folder is left out.
pub fn import_choices(env: &dyn ImportEnv, device_name: &str, guid: &str) -> Vec<String> {
    let own = if device_name.is_empty() && guid.is_empty() {
        None
    } else {
        Some(env.device_dir(device_name, guid))
    };
    env.module_files()
        .iter()
        .filter_map(|file| {
            let parent = file.parent()?;
            if own.as_ref().is_some_and(|o| same_path(o, parent)) {
                return None;
            }
            Some(name_of(parent))
        })
        .collect()
}

/// `resolve_import_source(folder_name)`: the module file "Import from" names: a device
/// folder's name (its `module.json`), or a path or `file:` URL of a file. None when there is
/// no such file.
pub fn resolve_import_source(env: &dyn ImportEnv, folder_name: &str) -> Option<PathBuf> {
    let raw = folder_name.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains("://") || raw.to_lowercase().starts_with("file:") {
        let src = local_path(raw);
        let blank = src.as_os_str().is_empty() || src.as_os_str() == ".";
        return if !blank && src.is_file() {
            Some(src)
        } else {
            None
        };
    }
    if !raw.contains('/') && !raw.contains('\\') && !RESERVED.contains(&raw.to_lowercase().as_str())
    {
        if let Some(named) = env.named_dir(raw) {
            let file = module_file_in(&named);
            if file.is_file() {
                return Some(file);
            }
        }
    }
    let direct = PathBuf::from(raw);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct);
    }
    None
}

/// `move_aside(device_name, guid)`: Start Fresh: moves the device's damaged module file aside
/// (kept, not deleted, 03 S66). None when the file is not damaged; `Err` when the move failed.
pub fn move_aside(
    env: &dyn ImportEnv,
    device_name: &str,
    guid: &str,
) -> io::Result<Option<PathBuf>> {
    let path = env.module_file(device_name, guid);
    if module_file_io::damage_reason(&path).is_empty() {
        return Ok(None);
    }
    env.move_aside_path(&path, &env.bad_stamp()).map(Some)
}

// ---- the Undo of "Import from" -------------------------------------------------------------

/// The module store's import and undo half: "Import from" and its Undo, one per device and
/// window (03 S59, GL-087), kept in the one Undo Import book (08 gap #22) the app shares with
/// Export / Import Device.
#[derive(Default)]
pub struct ModuleImport {
    undo: Arc<Mutex<ImportUndo>>,
}

/// The files of the device's `pictures` folder.
fn pictures_in(folder: &Path) -> BTreeSet<PathBuf> {
    std::fs::read_dir(folder.join(PICTURES))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default()
}

impl ModuleImport {
    /// With a book of its own.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeping its records in the program's one Undo Import book.
    pub fn sharing(undo: Arc<Mutex<ImportUndo>>) -> Self {
        Self { undo }
    }

    /// `can_undo_file_import`: this device's last "Import from" in this window can be undone
    /// (with no device named: any).
    pub fn can_undo(&self, device_name: &str, guid: &str, window: &str) -> bool {
        lock(&self.undo).can_undo_module(device_name, guid, window)
    }

    /// `drop_file_import_undo`: the import stays: its Undo is dropped. With no device named,
    /// every one is.
    pub fn drop_undo(&self, device_name: &str, guid: &str, window: &str) {
        lock(&self.undo).drop_module_undo(device_name, guid, window);
    }

    /// The question Undo asks first when files of the import were saved again since (08 Q5,
    /// question 37 a); "" when there is none.
    pub fn undo_question(
        &self,
        env: &dyn ImportEnv,
        device_name: &str,
        guid: &str,
        window: &str,
    ) -> String {
        let found = lock(&self.undo).module_record(device_name, guid, window);
        let Some((_, record)) = found else {
            return String::new();
        };
        let changed = record.changed_since(&ModuleFiles(env));
        if changed.is_empty() {
            String::new()
        } else {
            crate::import_undo::changed_question(&changed, "Undo")
        }
    }

    /// `undo_file_import`: puts this device's previous file back (or removes the new one),
    /// removes the pictures the import copied in and a folder it made (03 S59, 08 S85, by
    /// Restore Import's rules, questions 35-38 a). Files saved again since the import are
    /// asked about first: the question comes back and nothing changes. The chosen file is not
    /// touched. What happened, in words.
    pub fn undo(&self, env: &dyn ImportEnv, device_name: &str, guid: &str, window: &str) -> String {
        self.undo_with(env, device_name, guid, window, false)
    }

    /// [`undo`](Self::undo) after the question was answered: files saved since go back too.
    pub fn undo_anyway(
        &self,
        env: &dyn ImportEnv,
        device_name: &str,
        guid: &str,
        window: &str,
    ) -> String {
        self.undo_with(env, device_name, guid, window, true)
    }

    fn undo_with(
        &self,
        env: &dyn ImportEnv,
        device_name: &str,
        guid: &str,
        window: &str,
        force: bool,
    ) -> String {
        // The files are put back without the book held.
        let found = lock(&self.undo).module_record(device_name, guid, window);
        let Some((key, record)) = found else {
            return "There's nothing to undo.".to_owned();
        };
        match ImportUndo::undo_module(&record, &ModuleFiles(env), force) {
            ModuleUndone::Nothing => "There's nothing to undo.".to_owned(),
            ModuleUndone::Ask(question) => question,
            ModuleUndone::Failed => UNDO_FAILED.to_owned(),
            ModuleUndone::Done { was_new, notes } => {
                lock(&self.undo).forget_module(&key);
                let note = if was_new {
                    "The new module file was removed."
                } else {
                    "The previous module file was put back."
                };
                let mut lines = vec![format!("Undone. {note}")];
                lines.extend(notes);
                lines.join("\n")
            }
        }
    }

    /// `import_file(device_name, guid, file_name, direction, window)`: copies another device's
    /// module file (`file_name`: its folder's name, or a file) onto this device's (03 S55). The
    /// chosen file stays where it is; the picture chips it names are copied into this device's
    /// pictures (no sharing, S133); the previous file is kept in this device's `imported/`
    /// (S58). A damaged current file is refused. What happened, in words (lines).
    pub fn import_file(
        &self,
        env: &dyn ImportEnv,
        device_name: &str,
        guid: &str,
        file_name: &str,
        direction: &str,
        window: &str,
    ) -> String {
        const UNREADABLE: &str = "That file couldn't be read.";
        let name = device_name.trim();
        if name.is_empty() {
            return UNREADABLE.to_owned();
        }
        let Some(src) = resolve_import_source(env, file_name).filter(|s| s.is_file()) else {
            return UNREADABLE.to_owned();
        };
        let dest = env.module_file(name, guid);
        let resolved = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if same_path(&resolved(&src), &resolved(&dest)) {
            return "That file is already this device's file.".to_owned();
        }
        let Some(doc) = env.read_doc(&src) else {
            env.trace("READ", window, "import_file", &src, "error");
            return UNREADABLE.to_owned();
        };
        env.trace("READ", window, "import_file", &src, "ok");
        if doc.get("kind").and_then(Value::as_str) != Some("control.hardware") {
            return "That file isn't a module file.".to_owned();
        }
        let target = if direction.trim().to_lowercase() == "dest" {
            "dest"
        } else {
            "source"
        };
        let source_direction = file_direction(&doc, &src);
        if target == "source" && source_direction == Direction::Dest {
            return "This file is for a vJoy, so it can't be imported onto a stick.".to_owned();
        }
        if target == "dest" && source_direction == Direction::Source {
            return "This file is for a stick, so it can't be imported onto a vJoy.".to_owned();
        }
        // Built-ins without hardware (Keyboard, Logical Device) have no plugged-in buttons,
        // axes and hats to check against: by class (03 S90b).
        let kind = env.device_kind(guid, name);
        let keep_keys = can_kind(Can::KeyClaim, &kind);
        let no_limits = can_kind(Can::NoHardwareLimits, &kind);
        // A device that isn't plugged in isn't refused (03 S57, S150): its stored list checks the
        // file; with only the ticked controls known, the file keeps all of its controls.
        let limits = if no_limits {
            Some(Limits::default())
        } else {
            env.connected_limits(guid)
                .or_else(|| dest.is_file().then(|| file_limits(&doc)))
        };
        let Some(limits) = limits else {
            return "This device isn't set up on this PC, so the file can't be imported onto it."
                .to_owned();
        };
        const CURRENT_BAD: &str = "The current file couldn't be read, so it wasn't replaced.";
        let mut previous_background: Vec<Value> = Vec::new();
        let mut previous_bytes: Option<Vec<u8>> = None;
        if dest.is_file() {
            let Ok(bytes) = std::fs::read(&dest) else {
                env.trace("READ", window, "import_file", &dest, "error");
                return CURRENT_BAD.to_owned();
            };
            let parsed = String::from_utf8(bytes.clone())
                .map_err(|_| ())
                .and_then(|text| crate::pyjson::parse(&text).map_err(|_| ()));
            let Ok(parsed) = parsed else {
                env.trace("READ", window, "import_file", &dest, "error");
                return CURRENT_BAD.to_owned();
            };
            let Value::Object(previous) = parsed else {
                return CURRENT_BAD.to_owned();
            };
            if let Some(Value::Array(nodes)) = previous.get("nodes") {
                previous_background = nodes.iter().filter(|n| is_background(n)).cloned().collect();
            }
            previous_bytes = Some(bytes);
        }
        let (mut payload, left) = prepare_imported_doc(
            &doc,
            name,
            guid,
            target,
            &limits,
            keep_keys,
            &previous_background,
        );
        const NOT_WRITTEN: &str = "The module file couldn't be written.";
        // A folder the import makes goes with its Undo (question 36 a).
        let expected = env.device_dir(name, guid);
        let existed = expected.is_dir();
        let Ok(folder) = env.ensure_device_dir(name, guid) else {
            return NOT_WRITTEN.to_owned();
        };
        let made_dir = (!existed && same_path(&folder, &expected)).then(|| folder.clone());
        let dest = module_file_in(&folder);
        // Only the file's foreground brings pictures; the background's are this device's own
        // already.
        let foreground: Vec<Value> = match payload.get("nodes") {
            Some(Value::Array(nodes)) => nodes
                .iter()
                .filter(|n| !is_background(n))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let mut imported = Map::new();
        imported.insert("nodes".into(), Value::Array(foreground));
        let chips: Vec<String> = env
            .named_refs(&Value::Object(imported))
            .into_iter()
            .collect();
        // The pictures copied in go with the Undo (question 35 a): a copy is always a new file.
        let pictures_before = pictures_in(&folder);
        let moved = if chips.is_empty() {
            BTreeMap::new()
        } else {
            let from = src.parent().map(Path::to_path_buf).unwrap_or_default();
            match env.copy_pictures(&from, &chips, &folder) {
                Ok(moved) => moved,
                Err(_) => return NOT_WRITTEN.to_owned(),
            }
        };
        if !moved.is_empty() {
            if let Some(Value::Array(nodes)) = payload.get_mut("nodes") {
                for node in nodes.iter_mut().filter(|n| !is_background(n)) {
                    rename_refs(node, &moved);
                }
            }
        }
        let mut text = dumps(&Value::Object(payload.clone()), &Style::indent(2));
        text.push('\n');
        if env.replace(&dest, text.as_bytes(), window, false).is_err() {
            return NOT_WRITTEN.to_owned();
        }
        let claim = as_map(payload.get("claim"));
        let friendly = as_map(claim.get("friendly"));
        let count = |key: &str| match claim.get(key) {
            Some(Value::Array(list)) => list.len(),
            _ => 0,
        };
        let mut lines = vec![
            format!("Imported into {}.", name_of(&folder)),
            copied_sentence(
                count("buttons"),
                count("axes"),
                count("hats"),
                count("keys"),
            ),
        ];
        if !friendly.is_empty() {
            lines.push(count_phrase(
                friendly.len(),
                "name was copied.",
                "names were copied.",
            ));
        }
        let left = left.trim();
        lines.push(if left.is_empty() {
            "Everything in the file was copied.".to_owned()
        } else {
            left.to_owned()
        });
        if previous_background.is_empty() {
            lines.push("No background was copied from the chosen file.".to_owned());
        } else {
            lines.push("This device's background was kept.".to_owned());
        }
        lines.push("Your profile's actions weren't changed.".to_owned());
        lines.push("The chosen file was left where it was.".to_owned());
        if let Some(bytes) = &previous_bytes {
            let backup = unique_archive(env, &folder, "module");
            match env.replace(&backup, bytes, window, false) {
                Ok(()) => {
                    lines.push("The previous file was saved as".to_owned());
                    lines.push(name_of(&backup).replace('-', "\u{2011}"));
                }
                Err(_) => lines
                    .push("The previous file couldn't be saved in the imported folder.".to_owned()),
            }
        }
        let mut files: Vec<Written> = vec![(dest, previous_bytes)];
        files.extend(
            pictures_in(&folder)
                .difference(&pictures_before)
                .map(|picture| (picture.clone(), None)),
        );
        lock(&self.undo).record_module(name, guid, window, files, made_dir);
        lines.join("\n")
    }
}

const UNDO_FAILED: &str = "Undo failed. The previous module file couldn't be put back.";

#[cfg(test)]
mod tests;
