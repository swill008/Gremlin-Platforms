// SPDX-License-Identifier: GPL-3.0-only

//! J2-W9A: the Modules page's Rust backend ([`ModulesBackend`]: Home's cards, Configure
//! Module's list and the module file watch), replacing `rust_install._ModulesBackend` and the
//! page state of `gremlin/ui/module_model.py` (`_image_state`, `_put_image_state`,
//! `_logical_picture`, `_put_logical_picture`, `import_photo`, `_load_module_doc`,
//! `_local_file`, `_takes_image`) line by line.
//!
//! What this file holds is the rule over the owners: the module store and its pictures
//! ([`ModulePicturesOwner`], the one writer), the settings ([`ConfigOwner`]: the `display` /
//! `status` card layout options) and the clock. What no Rust owner holds yet (the devices
//! and their photos, the open profile's wires, the output module's claims and vJoy reads,
//! the keyboard and OSC tables, the Logical Device file's place, the store's import and undo
//! half) is the port [`ModulesWorld`]: the app implements it at J3, the tests use fakes.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use gremlin_core::clock::Clock;
use gremlin_core::config::{PropertyType, Value as CfgValue};
use gremlin_core::device_zip::{device_image_ref, device_photo_ref, normal_ref, picture_ref};
use gremlin_core::error::GremlinError;
use gremlin_core::library::{os_error_text_paths, os_strerror, OsStyle};
use gremlin_core::module_file_io::{damage_reason, py_path_text, ModuleFileDamaged};
use gremlin_core::module_pictures::{local_path, ModulePicturesOwner, PictureSrc};
use gremlin_core::modules::{self, is_output_name, plain_slug, Claim, Kind};
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::{ConfigOwner, Doc};
use gremlin_core::py_repr::{str_repr, value_repr};
use gremlin_core::pyjson;
use gremlin_core::sync::lock;
use serde_json::{json, Map, Value};

use crate::driver_input_window::{
    apply_claim, save_input_of, DeviceInfo, Key, OscItem, SaveParams,
};
use crate::module_window::{
    apply_view, keyboard_guid, logical_guid, osc_guid, xbox_guid, CantSend, Card, Cards,
    DisconnectedDevice, PhysicalDevice, Status, VJoyDevice, VJoyUse, Wire,
};
use crate::modules_backend::ModulesBackend;

/// `module_model._CFG_SECTION` and `_CFG_GROUP`.
pub const SECTION: &str = "display";
pub const GROUP: &str = "status";
/// `module_model.LOGICAL_GUID`.
pub const LOGICAL_GUID: &str = "F0AF472F-8E17-493B-A1EB-7333EE8543F2";
/// The Logical Device's name in the store.
pub const LOGICAL_NAME: &str = "Logical Device";
/// `module_model._SETUP_EDIT`: Module Setup's edit (`HardwareProfile.beginEditFor(name,
/// "setup")`).
pub const SETUP_EDIT: &str = "setup";
/// `rust_install._ModulesBackend.CLAIM_CHECK_S`: how often an input card looks at its module
/// file for a newer save.
pub const CLAIM_CHECK: Duration = Duration::from_millis(500);
/// `module_model._PHOTO_EXT`.
const PHOTO_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".bmp"];

/// What the page asks of the rest of the program, until each owner is built in Rust.
pub trait ModulesWorld: Send + Sync {
    // ---- devices and their photos ----
    /// `device_initialization.physical_devices()`.
    fn physical_devices(&self) -> Vec<PhysicalDevice>;
    /// `device_initialization.vjoy_devices()`.
    fn vjoy_devices(&self) -> Vec<VJoyDevice>;
    /// `HardwareProfile.profilePhotoUrl(name)` for the device with `guid`.
    fn photo(&self, name: &str, guid: &str) -> String;
    /// `device_initialization.joystick_devices()` as (name, guid): the plugged-in sticks.
    fn joystick_devices(&self) -> Vec<(String, String)>;
    /// `device_aliases.display_name(key, raw)`.
    fn display_name(&self, key: &str, raw: &str) -> String;
    /// The device's controls (03 S151): its live list when plugged in, else the folder's;
    /// `None` for a device that is neither plugged in nor set up here. `name` ("" when not
    /// known) finds the folder of a device whose id changed (03 S109).
    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo>;
    /// `hardware.plugged_in(guid, name)`.
    fn device_connected(&self, guid: &str, name: &str) -> bool;
    // ---- the open profile and the output module ----
    /// `module_model._profile_wire_maps()`.
    fn wires(&self) -> Vec<Wire>;
    /// `output.cant_send_bindings()`.
    fn cant_send_bindings(&self) -> Vec<CantSend>;
    /// What sends to each vJoy (number, device id) and which used outputs its output module
    /// doesn't claim (03 S159).
    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse>;
    /// `output.vjoy_in_use_elsewhere(id)`.
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool;
    /// `id(shared_state.current_profile)`.
    fn profile_id(&self) -> u64;
    /// `shared_state.runtime_active()`.
    fn runtime_active(&self) -> bool;
    /// `registry.resolve_vjoy_id(name, guid)`; 0 when the module has none.
    fn resolve_vjoy_id(&self, name: &str, guid: &str) -> i64;
    /// `output.vjoy_state(vjoy_id, claim)`: the claimed outputs' values, as the snapshot
    /// [`dest_last_change`](Self::dest_last_change) compares.
    fn vjoy_state(&self, vjoy_id: i64, claim: &Claim) -> Value;
    /// `gate.dest_last_change(prev, snap)`: the (kind, id) that changed.
    fn dest_last_change(&self, prev: &Value, snap: &Value) -> Option<(String, i64)>;
    /// `gate.status_last_from_hid(direction)`.
    fn last_from_hid(&self, direction: &str) -> bool;
    // ---- names, tables and the keyboard ----
    /// `axis_names.short_name(number)`.
    fn axis_short(&self, number: i64) -> String;
    /// `osc_persist.osc_address(type_of(kind), hid)`; "" for no OSC rows.
    fn osc_address(&self, kind: &str, hid: i64) -> String;
    /// `claim._osc_uid(kind, number)`: the OSC input's uid.
    fn osc_uid_of(&self, kind: Kind, number: u32) -> Option<String>;
    /// `OscDevice().rows.rows()`.
    fn osc_items(&self) -> Vec<OscItem>;
    /// The keys `_load_keyboard` walks, in its order.
    fn keyboard_listed(&self) -> Vec<Key>;
    /// `keyboard.key_from_code(scan, extended)`.
    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key>;
    /// `module_model._typing_in_a_text_box()`.
    fn typing_in_a_text_box(&self) -> bool;
    // ---- program seams ----
    /// `persist_log(line)`.
    fn persist_log(&self, line: &str);
    /// `signal.configChanged.emit()`.
    fn config_changed(&self);
    /// `activity_log.trace(action, window, function, path, result)`.
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str);
    /// `module_file.report_refused(error)`: the refused-save message in the error dialog
    /// (`module_file_io::refused_report(error)` is its text).
    fn report_refused(&self, error: &ModuleFileDamaged);
    /// What PySide printed when a slot's `int` result overflowed (see
    /// [`ModulesBackend::slot_overflow`]).
    fn slot_overflow(&self, value: &str, past_64_bits: bool);
    /// `window_placement.split_ratio("home", old)`.
    fn split_ratio(&self, old: f64) -> f64;
    /// `window_placement.save_split("home", ratio)`.
    fn save_split(&self, ratio: f64) -> Result<(), String>;
    /// `logical_device_file.path()`.
    fn logical_file(&self) -> PathBuf;
    // ---- the store's import and undo half (not in core yet: J2W9A-IMPORT-STORE) ----
    /// The store-only slots that stand on `store.import_choices`, `import_file`,
    /// `resolve_import_source`, `can_undo_file_import`, `drop_file_import_undo`,
    /// `undo_file_import`, `move_aside`, `hardware_profile.delete_preview`,
    /// `delete_device` and `delete_module_file`: `module_file_names`, `import_module_file`,
    /// `import_can_undo`, `drop_import_undo`, `undo_last_import`, `delete_preview`,
    /// `delete_device`, `start_fresh`, `delete_module_file`. `Value::Null` for any other.
    fn store_call(&self, name: &str, args: &[&str]) -> Value;
}

/// The options the page keeps under `display` / `status` (`module_model._ensure_display_
/// options`): (name, type, initial, description, exposed, properties).
#[derive(Clone, Debug)]
pub struct StatusOption {
    pub name: &'static str,
    pub data_type: PropertyType,
    pub initial: CfgValue,
    pub description: &'static str,
    pub expose: bool,
    pub properties: &'static [(&'static str, f64)],
}

/// `module_model._ensure_display_options`' nine options, in its order.
pub fn status_options() -> Vec<StatusOption> {
    let text = |name, description| StatusOption {
        name,
        data_type: PropertyType::String,
        initial: CfgValue::Text(String::new()),
        description,
        expose: false,
        properties: &[],
    };
    vec![
        text(
            "hidden-slugs",
            "Ignored Status card slugs (comma separated).",
        ),
        StatusOption {
            name: "show-stubs",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(true),
            description: "Show a card for each device without a module.",
            expose: true,
            properties: &[],
        },
        text("card-order", "Status card order (comma separated slugs)."),
        StatusOption {
            name: "compact-view",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(false),
            description: "Status compact cards: text only, no device image.",
            expose: true,
            properties: &[],
        },
        StatusOption {
            name: "show-disconnected",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(true),
            description: "Show a card for each device seen before that isn't plugged in.",
            expose: true,
            properties: &[],
        },
        StatusOption {
            name: "split-mode",
            data_type: PropertyType::String,
            initial: CfgValue::Text("none".into()),
            description: "Status split: none, vertical, or horizontal.",
            expose: false,
            properties: &[],
        },
        StatusOption {
            name: "split-ratio",
            data_type: PropertyType::Float,
            initial: CfgValue::Float(0.5),
            description: "Status splitter position (0.2\u{2013}0.8).",
            expose: false,
            properties: &[("min", 0.2), ("max", 0.8)],
        },
        text("card-stacks", "Status card stacks (slug+slug|slug)."),
        text("card-sizes", "Status card sizes (slug=WxH)."),
        text(
            "kept-stubs",
            "Devices kept visible as stubs after Delete Device.",
        ),
    ]
}

// ---- Python's text of values ---------------------------------------------------------------

/// `repr(exc)` of an `OSError` as the store raised it: `PermissionError(13, 'Access is
/// denied')` (the arguments `OSError` keeps; the file name is not among them). The class
/// follows the errno, as Python's `OSError` picks it.
pub fn os_error_repr(error: &io::Error) -> String {
    if error.raw_os_error().is_none() {
        return format!("OSError({})", str_repr(&error.to_string()));
    }
    let head = os_error_text_paths(error, &[], OsStyle::Errno);
    let errno = head
        .strip_prefix("[Errno ")
        .and_then(|rest| rest.split_once(']'))
        .and_then(|(n, _)| n.parse::<i32>().ok());
    let Some(errno) = errno else {
        return format!("OSError({})", str_repr(&error.to_string()));
    };
    let class = match errno {
        1 | 13 => "PermissionError",
        2 => "FileNotFoundError",
        3 => "ProcessLookupError",
        4 => "InterruptedError",
        10 => "ChildProcessError",
        11 => "BlockingIOError",
        17 => "FileExistsError",
        20 => "NotADirectoryError",
        21 => "IsADirectoryError",
        32 => "BrokenPipeError",
        110 => "TimeoutError",
        _ => "OSError",
    };
    format!(
        "{class}({errno}, {})",
        str_repr(&os_strerror(error, OsStyle::WinError))
    )
}

/// `repr(exc)` of the error an owner returned for a failed write.
fn repr_of(error: &GremlinError) -> String {
    match error {
        GremlinError::Io { source, .. } => os_error_repr(source),
        other => format!("OSError({})", str_repr(&other.to_string())),
    }
}

/// Whether an owner's error was a `PermissionError` (`_remove_pictures_soon` waits for one).
fn is_permission(error: &GremlinError) -> bool {
    matches!(error, GremlinError::Io { source, .. } if source.kind() == io::ErrorKind::PermissionDenied)
}

/// `Path.as_uri()` of an absolute Windows path: `file:///C:/a%20b/c`.
pub fn as_uri(path: &Path) -> String {
    let text = py_path_text(path).replace('\\', "/");
    let (drive, rest) = match text.as_bytes() {
        [d, b':', ..] if d.is_ascii_alphabetic() => (&text[..2], &text[2..]),
        _ => ("", text.as_str()),
    };
    let mut out = String::from(if drive.is_empty() {
        if rest.starts_with("//") {
            "file:"
        } else {
            "file://"
        }
    } else {
        "file:///"
    });
    out.push_str(drive);
    for byte in rest.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `" ".join(text.split())`.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `list({int(k) for k in keys})`: CPython's set of small ints iterates in its table order,
/// the order a set builds by adding each key in turn (3.12: eight slots, linear probes of 9
/// then perturbation, resized to four times its size when the table is three-fifths full).
pub fn py_int_set_order(keys: &[i64]) -> Vec<i64> {
    const MODULUS: i128 = (1 << 61) - 1;
    fn hash_of(key: i64) -> u64 {
        let h = i128::from(key);
        let mut hash = if h >= 0 {
            h % MODULUS
        } else {
            -((-h) % MODULUS)
        };
        if hash == -1 {
            hash = -2;
        }
        hash as i64 as u64
    }
    fn place(table: &mut [Option<(i64, u64)>], key: i64, hash: u64) -> bool {
        let mask = table.len() - 1;
        let mut perturb = hash;
        let mut i = (hash as usize) & mask;
        loop {
            let probes = if i + 9 <= mask { 9 } else { 0 };
            for j in 0..=probes {
                match table[i + j] {
                    None => {
                        table[i + j] = Some((key, hash));
                        return true;
                    }
                    Some((held, _)) if held == key => return false,
                    Some(_) => {}
                }
            }
            perturb >>= 5;
            i = i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize)
                & mask;
        }
    }
    let mut table: Vec<Option<(i64, u64)>> = vec![None; 8];
    let mut used = 0usize;
    for &key in keys {
        if !place(&mut table, key, hash_of(key)) {
            continue;
        }
        used += 1;
        let mask = table.len() - 1;
        if used * 5 >= mask * 3 {
            let minused = if used > 50000 { used * 2 } else { used * 4 };
            let mut size = 8;
            while size <= minused {
                size <<= 1;
            }
            let old = std::mem::replace(&mut table, vec![None; size]);
            for (k, h) in old.into_iter().flatten() {
                place(&mut table, k, h);
            }
        }
    }
    table.into_iter().flatten().map(|(k, _)| k).collect()
}

/// `claim.claim_friendly(claim, kind, hid)`.
fn claim_friendly(world: &dyn ModulesWorld, claim: &Claim, kind: &str, hid: i64) -> String {
    let kind = match kind {
        "button" => Kind::Button,
        "axis" => Kind::Axis,
        "hat" => Kind::Hat,
        "key" => Kind::Key,
        _ => return String::new(),
    };
    let Ok(number) = u32::try_from(hid) else {
        return String::new();
    };
    claim.friendly_with(kind, number, &|k, n| world.osc_uid_of(k, n))
}

/// The module file's stamp: (mtime in ns, size).
fn stamp_of(path: &Path) -> Option<(i64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let ns = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((i64::try_from(ns).ok()?, i64::try_from(meta.len()).ok()?))
}

/// `base64.b64encode` of each file, as the models carry a picture state.
fn encode_files(files: &BTreeMap<String, Vec<u8>>) -> Value {
    let engine = base64::engine::general_purpose::STANDARD;
    Value::Object(
        files
            .iter()
            .map(|(name, data)| (name.clone(), Value::String(engine.encode(data))))
            .collect(),
    )
}

/// `_unb64`.
fn decode_files(files: Option<&Value>) -> BTreeMap<String, Vec<u8>> {
    let engine = base64::engine::general_purpose::STANDARD;
    files
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(name, text)| {
                    let data = engine.decode(text.as_str()?).ok()?;
                    Some((name.clone(), data))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn config_json(value: &CfgValue) -> Value {
    match value {
        CfgValue::Text(s) | CfgValue::Path(s) => Value::String(s.clone()),
        CfgValue::Int(i) => json!(i),
        CfgValue::Float(f) => json!(f),
        CfgValue::Bool(b) => json!(b),
        CfgValue::Json(v) => v.clone(),
        CfgValue::Hat(_) => Value::Null,
    }
}

fn config_value(value: &Value) -> CfgValue {
    match value {
        Value::String(s) => CfgValue::Text(s.clone()),
        Value::Bool(b) => CfgValue::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => CfgValue::Int(i),
            None => CfgValue::Float(n.as_f64().unwrap_or(0.0)),
        },
        other => CfgValue::Json(other.clone()),
    }
}

/// One input card's cached claim: (checked at, the file's stamp, the claim).
type SourceClaim = (Duration, Option<(i64, i64)>, Claim);

/// Per model: the claim caches of the last-input line.
#[derive(Default)]
struct Caches {
    /// slug -> (checked at, stamp, claim).
    source: HashMap<u64, HashMap<String, SourceClaim>>,
    /// slug -> (vJoy id, claim).
    dest: HashMap<u64, HashMap<String, (i64, Claim)>>,
    /// slug -> the last snapshot of its vJoy.
    snap: HashMap<u64, HashMap<String, Value>>,
}

/// The Modules page's backend.
pub struct RustModulesBackend {
    store: Arc<dyn ModulePicturesOwner>,
    config: Arc<dyn ConfigOwner>,
    world: Arc<dyn ModulesWorld>,
    clock: Arc<dyn Clock>,
    caches: Mutex<Caches>,
}

impl RustModulesBackend {
    pub fn new(
        store: Arc<dyn ModulePicturesOwner>,
        config: Arc<dyn ConfigOwner>,
        world: Arc<dyn ModulesWorld>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            config,
            world,
            clock,
            caches: Mutex::new(Caches::default()),
        }
    }

    /// `module_model._plog(action, **parts)`: `Persist <action> k=v ...`, each value as its
    /// Python repr.
    fn plog(&self, action: &str, parts: &[(&str, String)]) {
        let detail: Vec<String> = parts.iter().map(|(k, v)| format!("{k}={v}")).collect();
        self.world
            .persist_log(&format!("Persist {action} {}", detail.join(" ")));
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.store.module_file(name, guid)
    }

    fn read_path(&self, path: &Path) -> Doc {
        self.store.read_path(path)
    }

    /// `registry.read_doc(path)`: `None` for a file that can't be read (the read says so in
    /// the log, once).
    fn read_doc_of(&self, path: &Path) -> Option<Doc> {
        let doc = self.read_path(path);
        if doc.is_empty() && !damage_reason(path).is_empty() {
            return None;
        }
        Some(doc)
    }

    /// `module_model._load_module_doc(name, guid)`: the device's module file ({} when
    /// missing or damaged), with its "load" line.
    fn load_module_doc(&self, name: &str, guid: &str) -> Doc {
        let path = self.module_file(name, guid);
        let shown = str_repr(&py_path_text(&path));
        if !path.is_file() {
            self.plog(
                "load miss",
                &[
                    ("name", str_repr(name)),
                    ("guid", str_repr(guid)),
                    ("path", shown),
                ],
            );
            return Doc::new();
        }
        let Some(data) = self.read_doc_of(&path) else {
            self.plog(
                "load bad",
                &[
                    ("name", str_repr(name)),
                    ("guid", str_repr(guid)),
                    ("path", shown),
                ],
            );
            return Doc::new();
        };
        let claim = data.get("claim").and_then(Value::as_object);
        let count = |key: &str| {
            claim
                .and_then(|c| c.get(key))
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        };
        let nodes = data
            .get("nodes")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        self.plog(
            "load",
            &[
                ("name", str_repr(name)),
                ("guid", str_repr(guid)),
                ("path", shown),
                ("buttons", count("buttons").to_string()),
                ("axes", count("axes").to_string()),
                ("hats", count("hats").to_string()),
                ("nodes", nodes.to_string()),
                (
                    "view",
                    if data.contains_key("view") {
                        "True"
                    } else {
                        "False"
                    }
                    .to_owned(),
                ),
            ],
        );
        data
    }

    /// `module_model._local_file(source)`: a picked file (a `file:` URL or a plain path) as
    /// a local path, when it is a file.
    fn local_file_of(&self, source: &str) -> Option<PathBuf> {
        let text = source.trim();
        if text.is_empty() {
            return None;
        }
        let path = local_path(text);
        path.is_file().then_some(path)
    }

    /// `_remove_pictures_soon(paths)`: deletes picture files, waiting up to a second for
    /// one still open (the card's picture is read on another thread just after an Undo
    /// shows it, and Windows refuses to delete a file being read).
    fn remove_pictures_soon(&self, paths: &[PathBuf]) -> Result<(), GremlinError> {
        let deadline = self.clock.monotonic() + Duration::from_secs(1);
        loop {
            match self.store.remove_picture_files(paths) {
                Ok(()) => return Ok(()),
                Err(error) if is_permission(&error) => {
                    if self.clock.monotonic() > deadline {
                        return Err(error);
                    }
                    self.clock.sleep(Duration::from_millis(25));
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// `module_model.import_photo(name, guid, source)`: the Logical Device card's Add /
    /// Change Image (03 S88), outside any edit: the picture's reference for the device's
    /// photo, "" when nothing was copied.
    fn import_photo(&self, device_name: &str, guid: &str, source: &str) -> String {
        let name = collapsed(device_name);
        let Some(src) = self.local_file_of(source) else {
            return String::new();
        };
        if name.is_empty() {
            return String::new();
        }
        let path = self.module_file(&name, guid);
        let reason = damage_reason(&path);
        if !reason.is_empty() {
            self.world
                .trace("SAVE", "Configure Module", "importImage", &path, "damaged");
            self.world
                .report_refused(&ModuleFileDamaged::new(&path, &reason));
            return String::new();
        }
        let ext = src
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .filter(|e| PHOTO_EXT.contains(&e.as_str()))
            .unwrap_or_else(|| ".jpg".to_owned());
        let as_name = format!("photo{ext}");
        let pictures = self.store.device_dir(&name, guid).join("pictures");
        let dest = pictures.join(&as_name);
        if dest.is_file() {
            match (std::fs::canonicalize(&dest), std::fs::canonicalize(&src)) {
                (Ok(a), Ok(b)) if a == b => return picture_ref(&as_name),
                (Err(_), _) | (_, Err(_)) => return String::new(),
                _ => {}
            }
        }
        let reference = match self
            .store
            .put_picture(&name, guid, &PictureSrc::Path(src), &as_name)
        {
            Ok(reference) => reference,
            Err(error) => {
                self.plog(
                    "import image failed",
                    &[("name", str_repr(&name)), ("error", repr_of(&error))],
                );
                self.world
                    .trace("SAVE", "Configure Module", "importImage", &dest, "error");
                return String::new();
            }
        };
        let others: Vec<PathBuf> = photo_dot_files(&pictures)
            .into_iter()
            .filter(|p| file_name(p) != as_name)
            .collect();
        let _ = self.store.remove_picture_files(&others);
        self.world
            .trace("SAVE", "Configure Module", "importImage", &dest, "ok");
        reference
    }

    /// `rust_install._ModulesBackend.source_claim`: an input card's claim, read again only
    /// when its module file changed (looked at no more than twice a second).
    fn source_claim(&self, model: u64, slug: &str, name: &str, guid: &str) -> Claim {
        let now = self.clock.monotonic();
        let cached = lock(&self.caches)
            .source
            .get(&model)
            .and_then(|m| m.get(slug))
            .cloned();
        if let Some((at, _, claim)) = &cached {
            if now.saturating_sub(*at) < CLAIM_CHECK {
                return claim.clone();
            }
        }
        let path = self.module_file(name, guid);
        let stamp = stamp_of(&path);
        let claim = match cached {
            Some((_, held, claim)) if held == stamp => claim,
            _ => {
                let doc = if stamp.is_some() {
                    self.load_module_doc(name, guid)
                } else {
                    Doc::new()
                };
                if doc.is_empty() {
                    Claim::default()
                } else {
                    Claim::read(&doc)
                }
            }
        };
        lock(&self.caches)
            .source
            .entry(model)
            .or_default()
            .insert(slug.to_owned(), (now, stamp, claim.clone()));
        claim
    }

    /// `rust_install._ModulesBackend.dest_target`: the vJoy id and claim of an output
    /// card's output module, read once per reload.
    fn dest_target(&self, model: u64, slug: &str, name: &str, guid: &str) -> (i64, Claim) {
        let cached = lock(&self.caches)
            .dest
            .get(&model)
            .and_then(|m| m.get(slug))
            .cloned();
        if let Some(found) = cached {
            return found;
        }
        let vid = self.world.resolve_vjoy_id(name, guid);
        let doc = if vid != 0 {
            Some(self.load_module_doc(name, guid))
        } else {
            None
        };
        let claim = match doc {
            Some(doc) if !doc.is_empty() => Claim::read(&doc),
            _ => Claim::default(),
        };
        lock(&self.caches)
            .dest
            .entry(model)
            .or_default()
            .insert(slug.to_owned(), (vid, claim.clone()));
        (vid, claim)
    }

    /// The notices the page follows (`install_modules`' signal connections), delivered to
    /// `sink` as the Python slots were: at once on the main thread. `Home` is class 0,
    /// Configure Module's list 1 and the module file watch 2 (`module_model::notice`). The
    /// device-change event is not a hub topic: the app calls [`ModulesSink::notice`] with
    /// `(0, "devices")` and `(1, "devices")` for it.
    pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn ModulesSink>) -> Vec<SubscriptionId> {
        let mut made = Vec::new();
        let routes: [(Topic, &[(i32, &'static str)]); 7] = [
            (Topic::ProfileChanged, &[(0, "profile")]),
            (Topic::ConfigChanged, &[(0, "config")]),
            (Topic::BindingsChanged, &[(0, "bindings")]),
            (Topic::DeviceNamesChanged, &[(0, "names")]),
            (Topic::ModuleFilesChanged, &[(0, "files"), (2, "files")]),
            (Topic::LogicalDeviceReloaded, &[(0, "logical")]),
            (Topic::CantSendChanged, &[(0, "cantsend")]),
        ];
        for (topic, targets) in routes {
            let sink = Arc::clone(&sink);
            let handler: Handler = Arc::new(move |_| {
                for (class, kind) in targets {
                    sink.notice(*class, kind);
                }
            });
            made.push(hub.subscribe(topic, Delivery::Auto, handler));
        }
        made
    }
}

/// `photo.*` files of a folder, sorted by name (case ignored), files only.
fn photo_dot_files(pictures: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(pictures)
        .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    found.retain(|p| p.is_file() && file_name(p).to_lowercase().starts_with("photo."));
    found.sort_by_key(|p| file_name(p).to_lowercase());
    found
}

/// Where the page's notices go: the models' entry point (`module_model::notice`).
pub trait ModulesSink: Send + Sync {
    /// A notice for the models of `class` (0 Home, 1 Configure Module's list, 2 module file
    /// watch).
    fn notice(&self, class: i32, kind: &str);
}

/// Installs the Rust backend as the module models' (replaces an earlier one); the app calls
/// it once at start-up, before any QML loads (`install_modules` in the Python program). The
/// notices are followed with [`RustModulesBackend::follow`]; the app's sink calls
/// `module_model::notice(class, kind, "", "", 0.0, false)`.
pub fn install(backend: Arc<RustModulesBackend>) {
    crate::modules_backend::set_backend(backend);
}

// ---- Status ---------------------------------------------------------------------------------

impl Status for RustModulesBackend {
    fn value(&self, key: &str) -> Value {
        match self.config.value(SECTION, GROUP, key) {
            Ok(value) => config_json(&value),
            Err(_) => status_options()
                .iter()
                .find(|o| o.name == key)
                .map_or(Value::Null, |o| config_json(&o.initial)),
        }
    }

    fn write(&self, key: &str, value: Value) {
        if let Err(error) = self.config.set(SECTION, GROUP, key, config_value(&value)) {
            log::warn!(target: "system", "status save {key}: {error}");
        }
    }

    fn split_ratio(&self, old: f64) -> f64 {
        self.world.split_ratio(old)
    }

    fn save_split(&self, ratio: f64) -> Result<(), String> {
        self.world.save_split(ratio)
    }

    /// `_logical_picture`: the Logical Device card's picture as Undo keeps it: its photo
    /// files (name -> bytes) and the bottom background picture node with its place.
    fn logical_picture(&self) -> Value {
        let mut files = BTreeMap::new();
        for path in self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID) {
            if let Ok(data) = std::fs::read(&path) {
                files.insert(file_name(&path), data);
            }
        }
        let doc = Value::Object(self.read_path(&self.world.logical_file()));
        let reference = device_photo_ref(&doc);
        let (mut node, mut index) = (Value::Null, 0);
        if let (false, Some(nodes)) = (
            reference.is_empty(),
            doc.get("nodes").and_then(Value::as_array),
        ) {
            for (at, item) in nodes.iter().enumerate() {
                let background = item.get("plane").and_then(Value::as_str) == Some("background");
                let src = match item.get("src") {
                    Some(v) if crate::module_window::truthy(v) => {
                        gremlin_core::py_repr::value_str(v)
                    }
                    _ => String::new(),
                };
                if background && normal_ref(&src) == reference {
                    node = item.clone();
                    index = at;
                    break;
                }
            }
        }
        json!({"files": encode_files(&files), "node": node, "index": index})
    }

    /// `_image_state`: a device's image as Home Undo keeps it.
    fn image_state(&self, device_name: &str, guid: &str) -> Value {
        let path = self.module_file(device_name, guid);
        let doc = if path.is_file() {
            Value::Object(self.read_path(&path))
        } else {
            json!({})
        };
        let reference = normal_ref(&self.store.device_image_ref(&doc));
        let mut files = BTreeMap::new();
        let found = if reference.is_empty() {
            None
        } else {
            self.store
                .find_picture(path.parent().unwrap_or(Path::new("")), &reference, None)
        };
        if let Some(found) = found {
            if let Ok(data) = std::fs::read(&found) {
                files.insert(file_name(&found), data);
            }
        }
        json!({"name": device_name, "guid": guid, "ref": reference, "files": encode_files(&files)})
    }

    /// `_put_logical_picture`: puts the Logical Device card's picture back as
    /// `logical_picture` kept it.
    fn put_logical_picture(&self, saved: &Value) -> Result<(), String> {
        let keep = decode_files(saved.get("files"));
        let pictures = self
            .store
            .device_dir(LOGICAL_NAME, LOGICAL_GUID)
            .join("pictures");
        for (name, data) in &keep {
            if std::fs::read(pictures.join(name)).is_ok_and(|held| &held == data) {
                continue;
            }
            self.store
                .put_picture(
                    LOGICAL_NAME,
                    LOGICAL_GUID,
                    &PictureSrc::Bytes(data.clone()),
                    name,
                )
                .map_err(|e| repr_of(&e))?;
        }
        let path = self.world.logical_file();
        let node = saved.get("node").filter(|n| !n.is_null()).cloned();
        let at = saved
            .get("index")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    self.store.set_device_photo(doc, "", folder.as_deref());
                    if let Some(node) = &node {
                        if !matches!(doc.get("nodes"), Some(Value::Array(_)))
                            && !doc.contains_key("nodes")
                        {
                            doc.insert("nodes".into(), Value::Array(Vec::new()));
                        }
                        if let Some(Value::Array(nodes)) = doc.get_mut("nodes") {
                            let place = usize::try_from(at).unwrap_or(0).min(nodes.len());
                            nodes.insert(place, node.clone());
                        }
                    }
                    true
                },
                "Home",
                true,
            )
            .map_err(|e| repr_of(&e))?;
        let now = self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID);
        let gone: Vec<PathBuf> = now
            .into_iter()
            .filter(|p| !keep.contains_key(&file_name(p)))
            .collect();
        self.remove_pictures_soon(&gone).map_err(|e| repr_of(&e))
    }

    /// `_put_image_state`: puts a device's image back as `image_state` kept it: its file,
    /// the module file's key (one write through the store, so History has it), and drops
    /// the image file the state doesn't name.
    fn put_image_state(&self, saved: &Value) -> Result<(), String> {
        let text = |key: &str| match saved.get(key) {
            Some(v) if crate::module_window::truthy(v) => gremlin_core::py_repr::value_str(v),
            _ => String::new(),
        };
        let (name, guid, reference) = (text("name"), text("guid"), text("ref"));
        let pictures = self.store.device_dir(&name, &guid).join("pictures");
        for (file, data) in decode_files(saved.get("files")) {
            let dest = pictures.join(&file);
            if std::fs::read(&dest).is_ok_and(|held| held == data) {
                continue;
            }
            self.store
                .put_picture_at(&dest, &PictureSrc::Bytes(data))
                .map_err(|e| repr_of(&e))?;
        }
        let path = self.module_file(&name, &guid);
        let mut old: Vec<String> = Vec::new();
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    old.push(normal_ref(&device_image_ref(&Value::Object(doc.clone()))));
                    if old[0] == reference {
                        return false;
                    }
                    if reference.is_empty() {
                        doc.shift_remove(gremlin_core::module_pictures::DEVICE_IMAGE_KEY);
                    } else {
                        doc.insert(
                            gremlin_core::module_pictures::DEVICE_IMAGE_KEY.into(),
                            Value::String(reference.clone()),
                        );
                    }
                    true
                },
                "Home",
                true,
            )
            .map_err(|e| repr_of(&e))?;
        if let Some(first) = old.first().filter(|o| !o.is_empty() && **o != reference) {
            let gone = self
                .store
                .find_picture(path.parent().unwrap_or(Path::new("")), first, None);
            let doc = Value::Object(self.read_path(&path));
            let named: std::collections::BTreeSet<String> = self
                .store
                .named_refs(&doc)
                .iter()
                .map(|r| normal_ref(r))
                .collect();
            if let Some(gone) = gone.filter(|_| !named.contains(first)) {
                self.remove_pictures_soon(&[gone])
                    .map_err(|e| repr_of(&e))?;
            }
        }
        Ok(())
    }
}

// ---- Cards ----------------------------------------------------------------------------------

impl Cards for RustModulesBackend {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.world.physical_devices()
    }

    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        self.world.vjoy_devices()
    }

    /// Every input device with a module file that is not plugged in (03 S96): a folder with
    /// a device id and a module file, whose id no live stick or vJoy has, that is not the
    /// Keyboard, OSC, the Logical Device or an output.
    fn disconnected_devices(&self) -> Vec<DisconnectedDevice> {
        let mut skip: Vec<String> = [keyboard_guid(), osc_guid(), xbox_guid(), logical_guid()]
            .iter()
            .map(|g| modules::norm_id(g))
            .collect();
        skip.extend(
            self.world
                .physical_devices()
                .iter()
                .map(|d| modules::norm_id(&d.guid)),
        );
        skip.extend(
            self.world
                .vjoy_devices()
                .iter()
                .map(|d| modules::norm_id(&d.guid)),
        );
        let mut found = Vec::new();
        let dirs = self.store.device_dirs();
        // The folders by id, to tell a stick whose folder is "<name> (N)" (02 S13).
        let entries: Vec<modules::FolderEntry> = dirs
            .iter()
            .map(|(key, dir)| modules::FolderEntry {
                path: dir.clone(),
                name: dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                id: key.clone(),
                shown: String::new(),
            })
            .collect();
        for (key, dir) in dirs {
            // A folder known by name only was made before its stick was ever plugged in.
            if key.starts_with("name:") || skip.contains(&key) {
                continue;
            }
            let file = gremlin_core::module_pictures::module_file_in(&dir);
            if !file.is_file() {
                continue;
            }
            let doc = self.read_doc_of(&file).unwrap_or_default();
            let text = |key: &str| match doc.get(key) {
                Some(v) if crate::module_window::truthy(v) => {
                    gremlin_core::py_repr::value_str(v).trim().to_owned()
                }
                _ => String::new(),
            };
            let own = text("device");
            let name = if own.is_empty() {
                text("boundName")
            } else {
                own
            };
            if name.is_empty()
                || is_output_name(&name)
                || text("direction").to_lowercase() == "dest"
            {
                continue;
            }
            // A module file that still holds the plain name of a stick whose folder is
            // "<name> (N)" is that stick's card, not the other device's (02 S13, 03 S96).
            let name = modules::numbered_folder_name(&entries, &key, &name).unwrap_or(name);
            let bound = text("boundGuidLocal");
            let guid = if bound.is_empty() {
                key.to_uppercase()
            } else {
                bound
            };
            found.push(DisconnectedDevice { name, guid });
        }
        found
    }

    fn card_key(&self, name: &str) -> String {
        let slug = plain_slug(name);
        if slug.is_empty() {
            "device".to_owned()
        } else {
            slug
        }
    }

    fn module_exists(&self, name: &str, guid: &str) -> bool {
        self.module_file(name, guid).is_file()
    }

    fn shown(&self, key: &str, raw: &str) -> String {
        if key.is_empty() {
            raw.to_owned()
        } else {
            self.world.display_name(key, raw)
        }
    }

    fn photo(&self, name: &str, guid: &str) -> String {
        self.world.photo(name, guid)
    }

    fn module_damage(&self, name: &str, guid: &str) -> String {
        damage_reason(&self.module_file(name, guid))
    }

    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize) {
        let claim = Claim::read(&self.load_module_doc(name, guid));
        (claim.buttons.len(), claim.axes.len(), claim.hats.len())
    }

    /// `_ModulesBackend.has_image`: an input card whose module file names a device image
    /// that is there.
    fn has_image(&self, row: &Card) -> bool {
        if !(row.direction == "source" && row.slug != "logical") {
            return false;
        }
        let name = if row.raw_name.is_empty() {
            &row.name
        } else {
            &row.raw_name
        };
        let path = self.module_file(name, &row.guid);
        if !path.is_file() {
            return false;
        }
        let doc = Value::Object(self.read_doc_of(&path).unwrap_or_default());
        let reference = self.store.device_image_ref(&doc);
        !reference.is_empty()
            && self
                .store
                .find_picture(path.parent().unwrap_or(Path::new("")), &reference, None)
                .is_some()
    }

    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        self.world.vjoy_in_use_elsewhere(id)
    }

    /// `_ModulesBackend.old_card_key`: the card key a stick's module folder was saved under.
    fn old_card_key(&self, guid: &str) -> Option<String> {
        let key = modules::norm_id(guid);
        if key.is_empty() {
            return None;
        }
        let found = self
            .store
            .device_dirs()
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, dir)| dir)?;
        let doc = self
            .read_doc_of(&gremlin_core::module_pictures::module_file_in(&found))
            .unwrap_or_default();
        let text = |key: &str| match doc.get(key) {
            Some(v) if crate::module_window::truthy(v) => gremlin_core::py_repr::value_str(v),
            _ => String::new(),
        };
        let first = text("boundName");
        let saved_as = if first.is_empty() {
            text("device")
        } else {
            first
        };
        Some(if saved_as.trim().is_empty() {
            String::new()
        } else {
            self.card_key(&saved_as)
        })
    }

    fn wires(&self) -> Vec<Wire> {
        self.world.wires()
    }

    fn cant_send_bindings(&self) -> Vec<CantSend> {
        self.world.cant_send_bindings()
    }

    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        self.world.vjoy_uses(vjoys)
    }
}

// ---- the models' own reads and writes --------------------------------------------------------

impl ModulesBackend for RustModulesBackend {
    fn status(&self) -> &dyn Status {
        self
    }

    fn cards(&self) -> &dyn Cards {
        self
    }

    fn plog(&self, line: &str) {
        self.world.persist_log(line);
    }

    fn config_changed(&self) {
        self.world.config_changed();
    }

    fn profile_id(&self) -> u64 {
        self.world.profile_id()
    }

    fn axis_short(&self, number: i64) -> String {
        self.world.axis_short(number)
    }

    fn view_doc(&self, name: &str, guid: &str) -> Map<String, Value> {
        let path = self.module_file(name, guid);
        if path.is_file() {
            let loaded = self.read_doc_of(&path);
            let result = if loaded.is_some() { "ok" } else { "error" };
            self.world.trace(
                "READ",
                "Output Configuration",
                "viewConfigJson",
                &path,
                result,
            );
            loaded.unwrap_or_default()
        } else {
            self.world.trace(
                "READ",
                "Output Configuration",
                "viewConfigJson",
                &path,
                "missing",
            );
            Map::new()
        }
    }

    fn save_view(&self, name: &str, guid: &str, incoming: &str) -> Option<String> {
        let path = match self.store.ensure_device_dir(name, guid) {
            Ok(dir) => gremlin_core::module_pictures::module_file_in(&dir),
            Err(error) => {
                self.plog(
                    "save view failed",
                    &[("name", str_repr(name)), ("error", repr_of(&error))],
                );
                return None;
            }
        };
        let shown = py_path_text(&path);
        self.plog(
            "save view",
            &[("name", str_repr(name)), ("path", str_repr(&shown))],
        );
        let incoming = pyjson::parse(incoming)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let who = "Output Configuration";
        let written = self.store.update_path(
            &path,
            &mut |doc| {
                apply_view(doc, &incoming, name);
                true
            },
            who,
            true,
        );
        let failed = |error: String| {
            self.plog(
                "save view failed",
                &[("path", str_repr(&shown)), ("error", error)],
            );
            self.world
                .trace("SAVE", who, "saveViewConfig", &path, "error");
        };
        match written {
            Ok(false) => return None,
            Ok(true) => {}
            Err(error) => {
                failed(repr_of(&error));
                return None;
            }
        }
        let read = std::fs::read(&path)
            .map_err(|e| os_error_repr(&e))
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "UnicodeDecodeError".to_owned()))
            .and_then(|text| {
                pyjson::parse(&text).map_err(|e| format!("JSONDecodeError({})", str_repr(&e)))
            });
        let doc = match read {
            Ok(Value::Object(doc)) => doc,
            Ok(_) => Map::new(),
            Err(error) => {
                failed(error);
                return None;
            }
        };
        self.world.trace("SAVE", who, "saveViewConfig", &path, "ok");
        if !doc.get("view").is_some_and(Value::is_object) {
            self.plog("save view mismatch", &[("path", str_repr(&shown))]);
            return None;
        }
        Some(shown)
    }

    fn source_friendly(
        &self,
        model: u64,
        slug: &str,
        name: &str,
        guid: &str,
        kind: &str,
        hid: i64,
    ) -> String {
        let claim = self.source_claim(model, slug, name, guid);
        claim_friendly(self.world.as_ref(), &claim, kind, hid)
    }

    fn clear_claims(&self, model: u64) {
        let mut caches = lock(&self.caches);
        caches.dest.remove(&model);
        caches.source.remove(&model);
    }

    fn osc_address(&self, guid: &str, kind: &str, hid: i64) -> String {
        if modules::guid_key(guid) != modules::guid_key(modules::UUID_OSC) {
            return String::new();
        }
        self.world.osc_address(kind, hid)
    }

    fn last_from_hid(&self, direction: &str) -> bool {
        self.world.last_from_hid(direction)
    }

    /// `_poll_dest_last`'s reads: outputs only change while a profile runs.
    fn dest_poll(
        &self,
        model: u64,
        rows: &[(String, String, String)],
    ) -> Vec<(String, String, i64, String)> {
        if !self.world.runtime_active() {
            lock(&self.caches).snap.insert(model, HashMap::new());
            return Vec::new();
        }
        let mut out = Vec::new();
        for (slug, name, guid) in rows {
            let (vid, claim) = self.dest_target(model, slug, name, guid);
            if vid == 0 {
                continue;
            }
            let snap = self.world.vjoy_state(vid, &claim);
            let prev = lock(&self.caches)
                .snap
                .entry(model)
                .or_default()
                .insert(slug.clone(), snap.clone());
            let prev = prev
                .filter(crate::module_window::truthy)
                .unwrap_or_else(|| json!({}));
            let Some((kind, hid)) = self.world.dest_last_change(&prev, &snap) else {
                continue;
            };
            let friendly = claim_friendly(self.world.as_ref(), &claim, &kind, hid);
            out.push((slug.clone(), kind, hid, friendly));
        }
        out
    }

    fn local_file(&self, url: &str) -> bool {
        self.local_file_of(url).is_some()
    }

    fn set_device_image(&self, name: &str, guid: &str, url: &str) -> bool {
        let Some(src) = self.local_file_of(url) else {
            return false;
        };
        !self
            .store
            .set_device_image(name, guid, &PictureSrc::Path(src), "Home", "")
            .is_empty()
    }

    fn remove_device_image(&self, name: &str, guid: &str) -> bool {
        match self.store.remove_device_image(name, guid, "Home") {
            Ok(done) => done,
            Err(error) => {
                self.plog(
                    "card image remove failed",
                    &[("name", str_repr(name)), ("error", repr_of(&error))],
                );
                false
            }
        }
    }

    fn logical_damaged(&self) -> bool {
        let path = self.world.logical_file();
        let reason = damage_reason(&path);
        if reason.is_empty() {
            return false;
        }
        self.world
            .report_refused(&ModuleFileDamaged::new(&path, &reason));
        true
    }

    fn logical_has_photo(&self) -> bool {
        !self
            .store
            .photo_files(LOGICAL_NAME, LOGICAL_GUID)
            .is_empty()
    }

    fn set_logical_image(&self, url: &str) -> bool {
        let path = self.world.logical_file();
        let reference = self.import_photo(LOGICAL_NAME, LOGICAL_GUID, url);
        if reference.is_empty() {
            return false;
        }
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    self.store
                        .set_device_photo(doc, &reference, folder.as_deref());
                    true
                },
                "Home",
                true,
            )
            .unwrap_or(false)
    }

    fn remove_logical_image(&self) -> bool {
        let path = self.world.logical_file();
        let found = self.store.photo_files(LOGICAL_NAME, LOGICAL_GUID);
        if self.store.remove_picture_files(&found).is_err() {
            return false;
        }
        let folder = path.parent().map(Path::to_path_buf);
        self.store
            .update_path(
                &path,
                &mut |doc| {
                    if device_photo_ref(&Value::Object(doc.clone())).is_empty() {
                        return false;
                    }
                    self.store.set_device_photo(doc, "", folder.as_deref());
                    true
                },
                "Home",
                true,
            )
            .is_ok()
    }

    /// The store-only slots of `ModuleListModel`, by name.
    fn store_call(&self, name: &str, args: &[&str]) -> Value {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        match name {
            "module_file_for" => json!(file_name(&self.store.device_dir(arg(0), arg(1)))),
            "id_key" => json!(self.store.id_key(arg(0), arg(1))),
            "maps_folder_url" => json!(as_uri(&self.store.folder())),
            "imported_folder_url" => {
                let mut result = as_uri(&self.store.folder());
                if !arg(0).is_empty() {
                    let base = self.store.device_dir(arg(0), arg(1));
                    if base.is_dir() {
                        let imported = base.join("imported");
                        result = as_uri(if imported.is_dir() { &imported } else { &base });
                    }
                }
                json!(result)
            }
            "module_file_exists" => json!(self.module_file(arg(0), arg(1)).is_file()),
            other => self.world.store_call(other, args),
        }
    }

    fn open_module(&self, name: &str, guid: &str) -> Map<String, Value> {
        let doc = self.load_module_doc(name, guid);
        let claim = Claim::read(&doc);
        let ids = |set: &std::collections::BTreeSet<u32>| {
            value_repr(&json!(set.iter().collect::<Vec<_>>()))
        };
        let friendly: Vec<Value> = claim
            .friendly
            .keys()
            .map(|k| Value::String(k.clone()))
            .collect();
        self.plog(
            "open module",
            &[
                ("name", str_repr(name)),
                ("guid", str_repr(guid)),
                ("buttons", ids(&claim.buttons)),
                ("axes", ids(&claim.axes)),
                ("hats", ids(&claim.hats)),
                ("friendly", value_repr(&Value::Array(friendly))),
            ],
        );
        doc
    }

    fn device_info(&self, guid: &str, name: &str) -> Option<DeviceInfo> {
        self.world.device_info(guid, name)
    }

    fn device_connected(&self, guid: &str, name: &str) -> bool {
        self.world.device_connected(guid, name)
    }

    fn osc_items(&self) -> Vec<OscItem> {
        self.world.osc_items()
    }

    fn keyboard_listed(&self) -> Vec<Key> {
        self.world.keyboard_listed()
    }

    fn key_from_code(&self, scan: i64, extended: bool) -> Option<Key> {
        self.world.key_from_code(scan, extended)
    }

    fn set_order(&self, keys: &[i64]) -> Vec<i64> {
        py_int_set_order(keys)
    }

    fn typing_in_a_text_box(&self) -> bool {
        self.world.typing_in_a_text_box()
    }

    /// `_same_device`: the id to keep (a re-plugged stick's new one).
    fn same_device(&self, event_guid: &str, guid: &str, name: &str) -> Option<String> {
        if modules::guid_key(event_guid) == modules::guid_key(guid) {
            return Some(guid.to_owned());
        }
        if name.is_empty() {
            return None;
        }
        let want = self.card_key(name);
        let event = modules::guid_key(event_guid);
        self.world
            .joystick_devices()
            .into_iter()
            .find(|(dev_name, dev_guid)| {
                modules::guid_key(dev_guid) == event
                    && (self.card_key(dev_name) == want || dev_name == name)
            })
            .map(|(_, dev_guid)| dev_guid)
    }

    fn claim_path(&self, name: &str, guid: &str) -> Result<String, String> {
        self.store
            .ensure_device_dir(name, guid)
            .map(|dir| py_path_text(&gremlin_core::module_pictures::module_file_in(&dir)))
            .map_err(|e| repr_of(&e))
    }

    /// `saveClaim`'s write (through the open edit, else the store) and its read back.
    fn write_claim(&self, args: &Value) -> Option<(Value, u64)> {
        let text = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let (name, guid) = (text("name"), text("guid"));
        let path = PathBuf::from(text("path"));
        let photo = text("photo");
        let remove_image = args
            .get("remove_image")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let output = is_output_name(&name);
        let input = save_input_of(args.get("input").unwrap_or(&Value::Null));
        let params = SaveParams {
            name: name.clone(),
            direction: text("direction"),
            guid: guid.clone(),
            connected: !guid.is_empty() && self.world.device_connected(&guid, &name),
            keyboard: args
                .get("keyboard")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            photo: photo.clone(),
            remove_image,
        };
        let normal = if photo.is_empty() {
            String::new()
        } else {
            normal_ref(&photo)
        };
        let folder = path.parent().map(Path::to_path_buf);
        let mut change = |doc: &mut Doc| -> bool {
            let mut needs_photo = false;
            apply_claim(
                doc,
                &input,
                &params,
                &mut |_, _| needs_photo = true,
                &|_| normal.clone(),
            );
            if needs_photo {
                // An output's photo: the bottom background picture (07 S127).
                self.store.set_device_photo(doc, &photo, folder.as_deref());
            }
            true
        };
        let editing = self
            .store
            .edit_temp_dir(&name, &guid, SETUP_EDIT)
            .join("state.json")
            .is_file();
        let who = "Configure Module";
        let shown = py_path_text(&path);
        let fail = |error: String| {
            self.plog(
                "save claim failed",
                &[("path", str_repr(&shown)), ("error", error)],
            );
        };
        let done = if editing {
            match self
                .store
                .commit_edit(&name, &guid, &mut change, SETUP_EDIT, who)
            {
                Ok(error) if error.is_empty() => Ok(true),
                Ok(error) => {
                    fail(str_repr(&error));
                    return None;
                }
                Err(error) => Err(error),
            }
        } else {
            self.store.update_path(&path, &mut change, who, true)
        };
        match done {
            Ok(false) => return None,
            Ok(true) => {
                if !editing && remove_image && !output {
                    // No edit to clean up after: the dropped image file goes here.
                    self.store.remove_unused_pictures(&name, &guid, None);
                }
            }
            Err(error) => {
                fail(repr_of(&error));
                self.world.trace("SAVE", who, "saveClaim", &path, "error");
                return None;
            }
        }
        let written = std::fs::read(&path)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| pyjson::parse(&t).ok());
        let Some(written) = written else {
            fail("JSONDecodeError".to_owned());
            self.world.trace("SAVE", who, "saveClaim", &path, "error");
            return None;
        };
        self.world.trace("SAVE", who, "saveClaim", &path, "ok");
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Some((written, size))
    }

    fn module_stamp(&self, name: &str, guid: &str) -> (String, Option<(i64, i64)>) {
        let path = self.module_file(name, guid);
        (py_path_text(&path), stamp_of(&path))
    }

    fn slot_overflow(&self, value: &str, past_64_bits: bool) {
        self.world.slot_overflow(value, past_64_bits);
    }

    fn read_doc(&self, name: &str, guid: &str) -> Option<Value> {
        let doc = self.read_path(&self.module_file(name, guid));
        (!doc.is_empty()).then_some(Value::Object(doc))
    }
}

#[cfg(test)]
mod tests;
