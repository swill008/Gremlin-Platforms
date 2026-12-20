// SPDX-License-Identifier: GPL-3.0-only

//! The module layer: hardware -> input module -> wiring -> output module -> driver.
//!
//! - Module files (`gremlin/modules/registry.py`, `claim.py`, `store.py` lookup):
//!   [`Module`], [`read_modules`], [`for_device`], [`Claim`].
//! - Input modules (`gremlin/modules/runtime.py`, `gate.py`): [`InputGate`], the claim
//!   check the input thread makes before the wiring (06 S100); [`Calibrations`], the
//!   curve applied to a raw axis on the way in (`gremlin/modules/calibration.py`,
//!   `event_handler._apply_calibration`, `util.with_center_calibration`).
//!   [`InputModules`] holds both for the input thread.
//! - The output module (`gremlin/modules/output.py`): [`OutputModule`] between the actions
//!   ([`VJoyWriter`], [`XboxWriter`]) and the drivers ([`VJoyDevices`], [`XboxPads`]): vJoy
//!   claims, opening and holding devices, the keep-alive Run timer (06 S54), the Xbox
//!   pads that are on, nothing sent while stopped (06 S4).
//!
//! The Logical Device and OSC need no claim (03 S90b): their events pass the gate. No UI,
//! no driver: the app implements [`VJoyDevices`] and [`XboxPads`] over `drivers`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::clock::Clock;
use crate::event::{
    HatDirection, InputId, InputType, InputValue, UUID_KEYBOARD, UUID_LOGICAL_DEVICE,
};
use crate::output::{
    ButtonHolds, VJoyHold, VJoyWrite, VJoyWriter, ValueHolds, XboxTarget, XboxValue, XboxWriter,
};
use crate::run_scope::{ActionTimer, AtStop, RunScope};
use crate::sync::lock;
use crate::trace::{self, Tracer};

/// OSC's device id (`gremlin/modules/ids.py` `OSC`).
pub const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
/// A device's module file and id file in its folder (`store.MODULE_FILE`, `ID_FILE`).
pub const MODULE_FILE: &str = "module.json";
pub const ID_FILE: &str = "device.json";
/// The program's own folders in the modules folder, never a device's (`store.RESERVED`).
pub const RESERVED: [&str; 6] = [
    "cache",
    "templates",
    "library",
    "recovery",
    "imported",
    "backup",
];
/// Folder names are cut to this (`store.NAME_LIMIT`).
const NAME_LIMIT: usize = 80;

/// Output claims are re-read at most this often (`output._CLAIM_TTL`).
const CLAIM_TTL: Duration = Duration::from_secs(1);
/// A vJoy that failed to open is tried again at most this often (`output._VJOY_RETRY`).
const VJOY_RETRY: Duration = Duration::from_secs(3);
/// A held vJoy with no write for this long is reset (`output._KEEP_ALIVE_S`, 06 S54).
pub const KEEP_ALIVE: Duration = Duration::from_secs(60);
/// Xbox pads run 1..=this.
const MAX_PADS: u32 = 4;

// ---- Ids and claims -----------------------------------------------------------------------

/// Python `ids.guid_key`: lower case, no braces or dashes; compare with it, never save it.
pub fn guid_key(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "")
        .to_lowercase()
}

/// Python `ids.stored_guid_key`: upper case, no braces or dashes (the files' form).
pub fn stored_guid_key(value: &str) -> String {
    value.to_uppercase().replace(['{', '}', '-'], "")
}

/// What a claim covers (`claim.KINDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Button,
    Axis,
    Hat,
    Key,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Axis => "axis",
            Self::Hat => "hat",
            Self::Key => "key",
        }
    }
}

/// Python `claim.kind_of`: `None` for an input type no claim covers.
pub fn kind_of(input_type: InputType) -> Option<Kind> {
    match input_type {
        InputType::JoystickButton => Some(Kind::Button),
        InputType::JoystickAxis => Some(Kind::Axis),
        InputType::JoystickHat => Some(Kind::Hat),
        InputType::Keyboard => Some(Kind::Key),
        _ => None,
    }
}

/// Python `int(x)` for the values a hand-edited file may hold; `None` where it raises.
fn py_int(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            // int(3.7) is 3; a float too big for i64 is not an id or a curve value.
            n.as_f64()
                .filter(|f| f.is_finite() && f.abs() < 9.0e18)
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Python `bool(x)`.
fn py_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `claim._ints`: the positive whole numbers, in order.
fn positive_ints(values: Option<&Value>) -> Vec<u32> {
    values
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(py_int)
                .filter(|&n| n > 0)
                .filter_map(|n| u32::try_from(n).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// A key as a Keyboard claim stores it: scan code, extended flag in bit 16 (`claim.key_id`).
pub fn key_id(scan_code: u32, extended: bool) -> u32 {
    (scan_code & 0xFFFF) | (u32::from(extended) << 16)
}

/// A module file's claim (`claim.read_claim`): which inputs (or outputs) it passes on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Claim {
    pub buttons: BTreeSet<u32>,
    pub axes: BTreeSet<u32>,
    pub hats: BTreeSet<u32>,
    /// Saved order (packed scan code and extended flag).
    pub keys: Vec<u32>,
    pub friendly: Map<String, Value>,
    /// A Keyboard module saved with no key ticked: none pass.
    pub keys_chosen: bool,
}

impl Claim {
    /// The `claim` of a module file; empty when it has none.
    pub fn read(doc: &Map<String, Value>) -> Self {
        let Some(raw) = doc.get("claim").and_then(Value::as_object) else {
            return Self::default();
        };
        Self {
            buttons: positive_ints(raw.get("buttons")).into_iter().collect(),
            axes: positive_ints(raw.get("axes")).into_iter().collect(),
            hats: positive_ints(raw.get("hats")).into_iter().collect(),
            keys: positive_ints(raw.get("keys")),
            friendly: raw
                .get("friendly")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            keys_chosen: raw.get("keysChosen").is_some_and(py_truthy),
        }
    }

    /// Claimed ids of one kind, sorted (`claim.claim_ids`).
    pub fn ids(&self, kind: Kind) -> BTreeSet<u32> {
        match kind {
            Kind::Button => self.buttons.clone(),
            Kind::Axis => self.axes.clone(),
            Kind::Hat => self.hats.clone(),
            Kind::Key => self.keys.iter().copied().collect(),
        }
    }

    /// `claim.claim_allows`.
    pub fn allows(&self, kind: Kind, id: u32) -> bool {
        match kind {
            Kind::Button => self.buttons.contains(&id),
            Kind::Axis => self.axes.contains(&id),
            Kind::Hat => self.hats.contains(&id),
            Kind::Key => self.keys.contains(&id),
        }
    }

    /// True when nothing at all is claimed (`claim.claim_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty()
            && self.axes.is_empty()
            && self.hats.is_empty()
            && self.keys.is_empty()
    }

    /// The user's name for a claimed input ("" when none; `claim.claim_friendly`) with no OSC
    /// rows known: an OSC claim (names by input uid, "osc:<uid>") reads as "".
    pub fn friendly(&self, kind: Kind, id: u32) -> String {
        self.friendly_with(kind, id, &|_, _| None)
    }

    /// `claim.claim_friendly`: an OSC claim keeps names only by input uid ("osc:<uid>",
    /// D-09-OSC-FILE, D-09-OSC-NAMEKEYS), its "button:N" keys are not read; `uid_of` is
    /// the OSC rows' `uid_of(type, number)` (`osc_rows.OscRows.uid_of`).
    pub fn friendly_with(
        &self,
        kind: Kind,
        id: u32,
        uid_of: &dyn Fn(Kind, u32) -> Option<String>,
    ) -> String {
        let name = |key: String| {
            self.friendly
                .get(&key)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        if self.friendly.keys().any(|k| k.starts_with("osc:")) {
            return match uid_of(kind, id).filter(|uid| !uid.is_empty()) {
                Some(uid) => name(format!("osc:{uid}")),
                None => String::new(),
            };
        }
        name(format!("{}:{id}", kind.name()))
    }
}

/// `claim.claim_allows_key`: no saved keys pass every key (what Configure shows) unless
/// saved with none ticked; a bare scan code from an older file still counts. No claim at
/// all passes every key too.
pub fn claim_allows_key(claim: Option<&Claim>, scan_code: u32, extended: bool) -> bool {
    let Some(claim) = claim else {
        return true;
    };
    if claim.keys.is_empty() {
        return !claim.keys_chosen;
    }
    let ident = key_id(scan_code, extended);
    claim.keys.contains(&ident) || claim.keys.contains(&(ident & 0xFFFF))
}

// ---- Calibration ---------------------------------------------------------------------------

/// One axis's calibration (`calibration.py` tuples: low, center low, center high, high,
/// with center).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Curve {
    pub low: i64,
    pub center_low: i64,
    pub center_high: i64,
    pub high: i64,
    pub with_center: bool,
}

impl Default for Curve {
    /// DirectInput's range with a centre (`calibration._DEFAULT`).
    fn default() -> Self {
        Self {
            low: -32768,
            center_low: 0,
            center_high: 0,
            high: 32767,
            with_center: true,
        }
    }
}

/// Why a curve can't be used (`calibration.curve_problem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveProblem {
    /// Low not below high.
    Range,
    /// The centre outside low..high.
    Center,
}

impl Curve {
    pub fn problem(&self) -> Option<CurveProblem> {
        if self.low >= self.high {
            return Some(CurveProblem::Range);
        }
        if self.with_center
            && !(self.low <= self.center_low
                && self.center_low <= self.center_high
                && self.center_high <= self.high)
        {
            return Some(CurveProblem::Center);
        }
        None
    }

    /// A stored curve (`calibration._as_tuple`); `None` when it is not a usable one.
    pub fn from_value(raw: &Value) -> Option<Self> {
        let items = raw.as_array().filter(|a| a.len() >= 5)?;
        let curve = Self {
            low: py_int(&items[0])?,
            center_low: py_int(&items[1])?,
            center_high: py_int(&items[2])?,
            high: py_int(&items[3])?,
            with_center: py_truthy(&items[4]),
        };
        curve.problem().is_none().then_some(curve)
    }

    /// A raw axis value as -1..1 (`util.with_center_calibration` /
    /// `util.no_center_calibration`).
    pub fn apply(&self, raw: i64) -> f64 {
        let value = raw.clamp(self.low, self.high.max(self.low));
        let f = |n: i64| n as f64;
        if self.with_center {
            if value < self.center_low {
                f(value - self.center_low) / f(self.center_low - self.low)
            } else if value <= self.center_high {
                0.0
            } else {
                f(value - self.center_high) / f(self.high - self.center_high)
            }
        } else if self.high <= self.low {
            -1.0
        } else {
            f(value - self.low) / f(self.high - self.low) * 2.0 - 1.0
        }
    }
}

/// A raw axis value with the default curve (`util.with_default_center_calibration`).
pub fn default_calibration(raw: i64) -> f64 {
    Curve::default().apply(raw)
}

/// Older program data's curve for (device id, axis), when it has one
/// (`Configuration.get_calibration`); the module file wins over it.
pub type CalibrationFallback = Arc<dyn Fn(&str, u32) -> Option<Curve> + Send + Sync>;

/// The curves of the connected sticks, by device (`event_handler._calibrations`).
#[derive(Clone, Default)]
pub struct Calibrations {
    curves: HashMap<String, BTreeMap<u32, Curve>>,
    fallback: Option<CalibrationFallback>,
    /// The older data's curve of each (device, axis) asked so far: read once, then kept
    /// (Python `calibration.py` caches its curves); a reload builds a new, empty one.
    resolved: Arc<Mutex<HashMap<(String, u32), Curve>>>,
    /// The (device, axis) pairs already logged as having no calibration data (Python
    /// `log_once`, "calibration" key); a reload builds a new, empty set.
    no_data_logged: Arc<Mutex<HashSet<(String, u32)>>>,
}

impl Calibrations {
    /// Each connected stick's curves from its input module (`calibration._source_modules`,
    /// `values_for_device`): none for a stick without one, an output module, or Keyboard,
    /// OSC and Logical Device files. The sticks are the connected devices; no aliases or
    /// twin names are known (see [`Calibrations::build_with`]).
    pub fn build(
        modules: &[Module],
        sticks: &[ConnectedDevice],
        fallback: Option<CalibrationFallback>,
    ) -> Self {
        let ctx = DeviceContext {
            sticks: sticks.to_vec(),
            ..DeviceContext::default()
        };
        Self::build_with(modules, &folders_of(modules), &ctx, fallback)
    }

    /// [`Calibrations::build`] with the device folders and what is known of the connected
    /// devices (`ctx.sticks` are the ones calibrated).
    pub fn build_with(
        modules: &[Module],
        folders: &[FolderEntry],
        ctx: &DeviceContext,
        fallback: Option<CalibrationFallback>,
    ) -> Self {
        let mut curves = HashMap::new();
        for stick in &ctx.sticks {
            let Some(module) = for_device_in(modules, folders, ctx, &stick.name, &stick.guid)
            else {
                continue;
            };
            if module.is_output() || is_internal_input_name(&module.slug) {
                continue;
            }
            curves.insert(guid_key(&stick.guid), module.calibration.clone());
        }
        Self {
            curves,
            fallback,
            resolved: Arc::default(),
            no_data_logged: Arc::default(),
        }
    }

    /// The curve of one axis: the module file's, else the older data's (read once per
    /// device and axis, then kept), else the default.
    pub fn curve(&self, device_guid: &str, axis: u32) -> Curve {
        if let Some(curve) = self
            .curves
            .get(&guid_key(device_guid))
            .and_then(|c| c.get(&axis))
        {
            return *curve;
        }
        let Some(older) = &self.fallback else {
            self.log_no_data(device_guid, axis);
            return Curve::default();
        };
        let key = (guid_key(device_guid), axis);
        if let Some(curve) = lock(&self.resolved).get(&key) {
            return *curve;
        }
        // Asked outside the lock: the fallback reads the Config.
        let found = older(device_guid, axis).filter(|c| c.problem().is_none());
        if found.is_none() {
            self.log_no_data(device_guid, axis);
        }
        let curve = found.unwrap_or_default();
        lock(&self.resolved).insert(key, curve);
        curve
    }

    /// The default centred curve is used: say so once per axis, at Info (Python
    /// `_apply_calibration` with `log_once`).
    fn log_no_data(&self, device_guid: &str, axis: u32) {
        let first = lock(&self.no_data_logged).insert((guid_key(device_guid), axis));
        if first {
            log::info!(target: "system", "No calibration data for {device_guid} - Axis {axis}");
        }
    }

    /// A raw axis value of the device as -1..1 (`_apply_calibration`).
    pub fn apply(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        self.curve(device_guid, axis).apply(raw)
    }
}

// ---- Module files --------------------------------------------------------------------------

/// The words that mark a file as an output module (`registry._OUTPUT_WORDS`).
const OUTPUT_WORDS: [&str; 3] = ["dest", "target", "output"];

/// Python `registry.plain_slug`: lower case, runs of other characters as one "_".
pub fn plain_slug(name: &str) -> String {
    let mut raw = name.trim().to_lowercase();
    if raw.ends_with(".json") {
        raw.truncate(raw.len() - 5);
    }
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// Gremlin's own Xbox output module's name (`registry.is_gremlin_xbox_name`):
/// `^xbox(?:_360_controller|_360_[1-4]|_pad_[1-4])?$` on the plain slug.
pub fn is_gremlin_xbox_name(name: &str) -> bool {
    let slug = plain_slug(name);
    let Some(rest) = slug.strip_prefix("xbox") else {
        return false;
    };
    let pad = |tail: &str| matches!(tail, "1" | "2" | "3" | "4");
    rest.is_empty()
        || rest == "_360_controller"
        || rest.strip_prefix("_360_").is_some_and(pad)
        || rest.strip_prefix("_pad_").is_some_and(pad)
}

/// vJoy and Gremlin's Xbox modules are outputs whatever their file says
/// (`registry.is_output_name`).
pub fn is_output_name(name: &str) -> bool {
    plain_slug(name).starts_with("vjoy") || is_gremlin_xbox_name(name)
}

/// `registry.vjoy_id_from_name`: the first run of digits; 0 when none.
pub fn vjoy_id_from_name(name: &str) -> u32 {
    first_number(name).unwrap_or(0)
}

fn first_number(text: &str) -> Option<u32> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The pad of an Xbox output module (`output.xbox_pad_of`): "Xbox 360 Controller" is 1,
/// "Xbox 360 2" is 2 (the "360" is part of the name).
pub fn xbox_pad_of(name: &str) -> u32 {
    let pad = first_number(&name.replace("360", " ")).unwrap_or(1);
    if (1..=MAX_PADS).contains(&pad) {
        pad
    } else {
        1
    }
}

/// The name of pad N's Xbox output module: "Xbox 360 Controller" for pad 1, "Xbox 360 N"
/// otherwise; [`xbox_pad_of`] reads it back (`output.xbox_pad_name`).
pub fn xbox_pad_name(pad: u32) -> String {
    if pad == 1 {
        "Xbox 360 Controller".to_owned()
    } else {
        format!("Xbox 360 {pad}")
    }
}

/// Keyboard, OSC and the Logical Device by folder name (`device_class.is_internal_input`).
pub fn is_internal_input_name(name: &str) -> bool {
    let plain = name.split_whitespace().collect::<Vec<_>>().join(" ");
    matches!(
        plain.to_lowercase().as_str(),
        "keyboard" | "osc" | "logical device"
    )
}

/// Input module or output module (`registry.module_direction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Source,
    Dest,
}

/// `registry.module_direction`.
pub fn module_direction(doc: &Map<String, Value>, slug: &str, name: &str) -> Direction {
    let raw = doc
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if OUTPUT_WORDS.contains(&raw.as_str()) {
        return Direction::Dest;
    }
    let named = doc
        .get("device")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or(Some(name).filter(|s| !s.is_empty()))
        .unwrap_or(slug);
    if is_output_name(named) || is_output_name(slug) {
        Direction::Dest
    } else {
        Direction::Source
    }
}

/// One module file, `<modules>/<folder>/module.json` (`registry.Module`).
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// The folder's name.
    pub slug: String,
    pub dir: PathBuf,
    pub name: String,
    pub bound_guid: String,
    pub direction: Direction,
    pub claim: Claim,
    /// Axis -> curve, the usable ones of the file's `calibration`.
    pub calibration: BTreeMap<u32, Curve>,
    /// The id key the folder holds (`store.dir_id`): device.json's id, else the module's
    /// bound id in the stored form; "" when neither.
    pub folder_id: String,
}

impl Module {
    pub fn is_output(&self) -> bool {
        self.direction == Direction::Dest
    }

    /// The module in `doc`, read from folder `dir` (`registry._read`); `None` without a name.
    pub fn from_doc(dir: &Path, doc: &Map<String, Value>, device_id: &str) -> Option<Self> {
        let slug = dir.file_name()?.to_string_lossy().into_owned();
        let text = |key: &str| {
            doc.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let name = [text("device"), text("boundName"), slug.trim().to_owned()]
            .into_iter()
            .find(|n| !n.is_empty())?;
        let bound_guid = text("boundGuidLocal");
        let calibration = doc
            .get("calibration")
            .and_then(Value::as_object)
            .map(|axes| {
                axes.iter()
                    .filter_map(|(axis, curve)| {
                        // Python looks the curve up as `str(int(axis))`: "01" or " 1" never match.
                        let id: u32 = axis.parse().ok()?;
                        (id.to_string() == *axis).then_some(())?;
                        Some((id, Curve::from_value(curve)?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let folder_id = if device_id.trim().is_empty() {
            stored_guid_key(&bound_guid)
        } else {
            device_id.trim().to_owned()
        };
        Some(Self {
            direction: module_direction(doc, &slug, &name),
            claim: Claim::read(doc),
            dir: dir.to_path_buf(),
            slug,
            name,
            bound_guid,
            calibration,
            folder_id,
        })
    }
}

fn read_object(path: &Path) -> Option<Map<String, Value>> {
    let text = fs::read_to_string(path).ok()?;
    match crate::pyjson::parse(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(doc)) => Some(doc),
        Ok(_) => None,
        Err(error) => {
            log::warn!(target: "system", "Skipped damaged file {}: {error}", path.display());
            None
        }
    }
}

/// Every device's module file in `folder`, by folder name, the program's own folders left
/// out (`registry.modules`, `store.module_files`). A missing folder has none.
pub fn read_modules(folder: &Path) -> Vec<Module> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !RESERVED.contains(&n.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    dirs.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    dirs.iter()
        .filter_map(|dir| {
            let doc = read_object(&dir.join(MODULE_FILE))?;
            let id = read_object(&dir.join(ID_FILE))
                .and_then(|d| d.get("id").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            Module::from_doc(dir, &doc, &id)
        })
        .collect()
}

/// An id key compared (`store._norm`): "name:" keys by slug, ids by [`guid_key`].
pub fn norm_id(key: &str) -> String {
    let text = key.trim();
    if text.is_empty() {
        return String::new();
    }
    match text.get(..5) {
        Some(prefix) if prefix.eq_ignore_ascii_case("name:") => {
            format!("name:{}", plain_slug(&text[5..]))
        }
        _ => guid_key(&stored_guid_key(text)),
    }
}

/// Windows' own device names and this program's folders can't be a device's folder name
/// (`store._WINDOWS_RESERVED`).
fn is_windows_reserved(lower: &str) -> bool {
    matches!(lower, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            lower
                .strip_prefix(prefix)
                .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        })
}

/// `store._fix_end`: a trailing "." or space becomes "_" (Windows drops them).
fn fix_end(text: &str) -> String {
    let mut out = text.to_owned();
    if out.ends_with('.') || out.ends_with(' ') {
        out.pop();
        out.push('_');
    }
    out
}

/// A device's folder name from its shown name (`store.folder_name_for`): spaces collapsed,
/// characters a file name can't hold become "_", cut to 80 characters, a reserved name
/// (CON, LPT1, cache, templates ...) gets a trailing "_".
pub fn folder_name_for(shown: &str) -> String {
    let text = collapsed(shown);
    let out: String = text
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || u32::from(c) < 32 {
                '_'
            } else {
                c
            }
        })
        .take(NAME_LIMIT)
        .collect();
    let out = fix_end(&out);
    if out.is_empty() {
        return "Device".to_owned();
    }
    let lower = out.to_lowercase();
    if is_windows_reserved(&lower) || RESERVED.contains(&lower.as_str()) {
        if out.chars().count() >= NAME_LIMIT {
            let mut cut: String = out.chars().take(NAME_LIMIT - 1).collect();
            cut.push('_');
            return cut;
        }
        return format!("{out}_");
    }
    out
}

/// `store._numbered`: `base (n)`, the base cut so the whole fits in 80 characters.
fn numbered(base: &str, number: u32) -> String {
    let suffix = format!(" ({number})");
    let cut: String = base.chars().take(NAME_LIMIT - suffix.len()).collect();
    format!("{}{suffix}", fix_end(&cut))
}

/// Spaces collapsed (Python `" ".join(text.split())`).
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `store._same_name`: spaces collapsed, case ignored.
pub(crate) fn same_name(left: &str, right: &str) -> bool {
    collapsed(left).to_lowercase() == collapsed(right).to_lowercase()
}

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
fn twin_number(text: &str) -> Option<u32> {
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

static TOLD_NAME_ONLY: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `store._note_name_only`: a connected stick looked up by its name alone (twins share a
/// name, so each must be looked up by its id): said once per name.
fn note_name_only(ctx: &DeviceContext, name: &str) {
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

// ---- Device lookup: the folders (`store.device_dir`) ----------------------------------------

/// One device folder: its id (`store.dir_id`) and the shown name its device.json holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: PathBuf,
    /// The folder's name.
    pub name: String,
    /// The id key it holds: device.json's "id", else module.json's boundGuidLocal; "".
    pub id: String,
    /// device.json's "name"; "".
    pub shown: String,
}

/// A JSON object file read quietly (`store._read_json`): `{}` when missing or damaged.
pub fn read_json_quiet(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| crate::pyjson::parse(&text).ok())
        .and_then(|doc| doc.as_object().cloned())
        .unwrap_or_default()
}

fn text_of(doc: &Map<String, Value>, key: &str) -> String {
    doc.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// A folder entry read from disk.
fn folder_entry(path: &Path) -> FolderEntry {
    let device = read_json_quiet(&path.join(ID_FILE));
    let mut id = text_of(&device, "id");
    if id.is_empty() {
        id = stored_guid_key(&text_of(
            &read_json_quiet(&path.join(MODULE_FILE)),
            "boundGuidLocal",
        ));
    }
    FolderEntry {
        path: path.to_path_buf(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        id,
        shown: device
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    }
}

/// Every device folder in `base`, reserved folders left out, by name
/// (`store._device_folders` with `dir_id`).
pub fn read_folders(base: &Path) -> Vec<FolderEntry> {
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !RESERVED.contains(&n.to_string_lossy().to_lowercase().as_str()))
        })
        .collect();
    dirs.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    dirs.iter().map(|p| folder_entry(p)).collect()
}

/// The folders of these module files (a folder without a module file is not seen).
fn folders_of(modules: &[Module]) -> Vec<FolderEntry> {
    modules.iter().map(|m| folder_entry(&m.dir)).collect()
}

static TOLD_DUPLICATE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `store._index`: normalized id key -> folder. Two folders with one id (copied by hand):
/// the one named after the device wins, else the first by name.
fn folder_index(folders: &[FolderEntry]) -> HashMap<String, usize> {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (n, folder) in folders.iter().enumerate() {
        let key = norm_id(&folder.id);
        if key.is_empty() {
            continue;
        }
        let Some(&held) = index.get(&key) else {
            index.insert(key, n);
            continue;
        };
        let held = &folders[held];
        let named_after =
            |f: &FolderEntry| !f.shown.is_empty() && f.name == folder_name_for(&f.shown);
        if named_after(folder) && held.name != folder.name && !named_after(held) {
            index.insert(key.clone(), n);
        }
        let mut told = lock(&TOLD_DUPLICATE);
        if !told.contains(&key) {
            told.push(key);
            log::warn!(
                target: "system",
                "Device folders {} and {} have the same id",
                held.name,
                folder.name
            );
        }
    }
    index
}

/// `store.device_dirs()`: `{normalized id key: device folder}` for every folder with an id,
/// in the order the keys first appear (Python's dict order).
pub fn device_dirs(folders: &[FolderEntry]) -> Vec<(String, PathBuf)> {
    let index = folder_index(folders);
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for folder in folders {
        let key = norm_id(&folder.id);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        if let Some(&n) = index.get(&key) {
            out.push((key, folders[n].path.clone()));
        }
    }
    out
}

/// `store._may_use`: a folder of the device's name may be used: it has no id, the same
/// one, or one side is known by name only (a stick's folder saved before it was plugged in).
fn may_use(folder: &FolderEntry, key: &str) -> bool {
    let held = norm_id(&folder.id);
    let want = norm_id(key);
    held.is_empty()
        || want.is_empty()
        || held == want
        || held.starts_with("name:") != want.starts_with("name:")
}

/// A folder of the device's name that another stick's id holds may still be taken by a stick
/// with a new id (03 S109), when its real numbers are known: [`fits_stick`] then decides, by
/// the folder's stick being unplugged and the numbers of buttons, axes and hats being the same.
/// Without numbers a folder of another id stays refused, as in Python. So does an imported
/// setup that waits for the user's answer (03 S153): no stick takes it by its name.
fn may_take(folder: &FolderEntry, key: &str, ctx: &DeviceContext, guid: &str) -> bool {
    let held = norm_id(&folder.id);
    let want = norm_id(key);
    if held != want
        && !want.starts_with("name:")
        && crate::imported_setup::mark_of(&folder.path).is_some()
    {
        return false;
    }
    may_use(folder, key)
        || (!held.starts_with("name:")
            && !want.starts_with("name:")
            && ctx.counts.contains_key(&guid_key(guid)))
}

/// The real numbers of buttons, axes and hats of the stick a folder belongs to, as the
/// program stored them in the folder's `device.json` ("controls") when the stick was seen
/// with it or the folder was written (03 S109); none for a folder that never stored them.
pub fn stored_controls(folder: &Path) -> Option<(usize, usize, usize)> {
    let doc = read_json_quiet(&folder.join(ID_FILE));
    let controls = doc.get("controls")?.as_object()?;
    let count = |key: &str| controls.get(key)?.as_u64().map(|n| n as usize);
    Some((count("buttons")?, count("axes")?, count("hats")?))
}

/// How many axes a stick can have: ids 1 to 8 (X to Slider 2).
const ALL_AXES: usize = 8;

/// The controls a device has, by id, as far as the program knows them (03 S151).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownControls {
    /// Axis ids, in the driver's order.
    pub axes: Vec<u32>,
    pub buttons: Vec<u32>,
    pub hats: Vec<u32>,
    /// The whole list: false when only the ticked and named controls, and the numbers that
    /// were stored, are known.
    pub complete: bool,
}

impl KnownControls {
    /// The list of a device that has `buttons` buttons, `hats` hats and these axes.
    pub fn full(axes: Vec<u32>, buttons: u32, hats: u32) -> Self {
        Self {
            axes,
            buttons: (1..=buttons).collect(),
            hats: (1..=hats).collect(),
            complete: true,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.axes.is_empty() && self.buttons.is_empty() && self.hats.is_empty()
    }
}

/// The controls of the device a folder belongs to, while it isn't plugged in (03 S151): the
/// stored numbers and axis ids (`device.json`), else what the module file ticks and names.
pub fn known_controls(folder: &Path) -> KnownControls {
    let (ticked_buttons, ticked_axes, ticked_hats) = named_ids(folder);
    let mut known = KnownControls::default();
    if let Some((buttons, axes, hats)) = stored_controls(folder) {
        let count = |n: usize| u32::try_from(n).unwrap_or(0);
        let ids = match stored_axis_ids(folder) {
            Some(ids) if ids.len() == axes => Some(ids),
            _ if axes == ALL_AXES => Some((1..=count(ALL_AXES)).collect()),
            _ if axes == ticked_axes.len() => Some(ticked_axes.iter().copied().collect()),
            _ => None,
        };
        let complete = ids.is_some();
        known = KnownControls::full(ids.unwrap_or_default(), count(buttons), count(hats));
        known.complete = complete;
    }
    // What is ticked or named is always listed, so a save can't drop it.
    for (list, ticked) in [
        (&mut known.axes, ticked_axes),
        (&mut known.buttons, ticked_buttons),
        (&mut known.hats, ticked_hats),
    ] {
        for id in ticked {
            if !list.contains(&id) {
                list.push(id);
            }
        }
    }
    known
}

/// The axis ids stored with the numbers of [`stored_controls`]; none when they never were.
pub fn stored_axis_ids(folder: &Path) -> Option<Vec<u32>> {
    read_json_quiet(&folder.join(ID_FILE))
        .get("controls")?
        .get("axisIds")?
        .as_array()?
        .iter()
        .map(|id| id.as_u64().and_then(|n| u32::try_from(n).ok()))
        .collect()
}

/// The button, axis and hat ids a folder's module file ticks or names.
fn named_ids(folder: &Path) -> (BTreeSet<u32>, BTreeSet<u32>, BTreeSet<u32>) {
    let claim = Claim::read(&read_json_quiet(&folder.join(MODULE_FILE)));
    let (mut buttons, mut axes, mut hats) = (claim.buttons, claim.axes, claim.hats);
    for key in claim.friendly.keys() {
        let Some((kind, number)) = key.split_once(':') else {
            continue;
        };
        let Some(number) = number.parse::<u32>().ok().filter(|n| *n > 0) else {
            continue;
        };
        match kind {
            "button" => buttons.insert(number),
            "axis" => axes.insert(number),
            "hat" => hats.insert(number),
            _ => false,
        };
    }
    (buttons, axes, hats)
}

/// The highest button, axis and hat number a folder's module file claims or names (a claimed
/// id, or a friendly name "button:3"); 0 for none.
fn named_controls(folder: &FolderEntry) -> (usize, usize, usize) {
    let (buttons, axes, hats) = named_ids(&folder.path);
    let top = |ids: &BTreeSet<u32>| ids.iter().next_back().copied().unwrap_or(0) as usize;
    (top(&buttons), top(&axes), top(&hats))
}

/// A folder of the device's name may be taken by a stick with a new id (03 S109): a folder
/// that belongs to a stick (it holds an id of its own) is taken only when that stick isn't
/// plugged in and the real numbers of buttons, axes and hats are the same as the stored ones
/// of the stick the folder belongs to. A folder that stored none is refused only when it
/// claims or names a control this stick doesn't have; a stick whose numbers aren't known
/// can't contradict.
pub(crate) fn fits_stick(folder: &FolderEntry, ctx: &DeviceContext, guid: &str) -> bool {
    let held = norm_id(&folder.id);
    if held.is_empty() || held.starts_with("name:") {
        return true;
    }
    let plugged = ctx
        .sticks
        .iter()
        .any(|stick| norm_id(&ctx.id_key(&stick.name, &stick.guid)) == held)
        || ctx
            .vjoys
            .iter()
            .any(|vjoy| norm_id(&stored_guid_key(&vjoy.guid)) == held);
    if plugged {
        return false;
    }
    let Some(&stick) = ctx.counts.get(&guid_key(guid)) else {
        return true;
    };
    match stored_controls(&folder.path) {
        Some(own) => stick == own,
        None => {
            let named = named_controls(folder);
            named.0 <= stick.0 && named.1 <= stick.1 && named.2 <= stick.2
        }
    }
}

/// `store.unique_name`: `base` when no other device's folder has it, else "base (2)", (3)
/// ...: the first free (03 S132). `keep`: a folder that may keep its name.
pub fn unique_name(folders: &[FolderEntry], base: &str, key: &str, keep: Option<&Path>) -> String {
    let named = |name: &str| {
        folders
            .iter()
            .find(|f| f.name.to_lowercase() == name.to_lowercase())
    };
    let mut number = 1;
    let mut name = base.to_owned();
    loop {
        match named(&name) {
            None => return name,
            Some(found) if keep.is_some_and(|k| k == found.path) => return name,
            Some(found) if !norm_id(key).is_empty() && norm_id(&found.id) == norm_id(key) => {
                return name
            }
            Some(_) => {}
        }
        number += 1;
        name = numbered(base, number);
    }
}

/// Where a device's folder is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceDir<'a> {
    Existing(&'a FolderEntry),
    /// The folder it would get, not made yet (`store.device_dir`'s last line).
    New(String),
}

/// `store.dir_of_id`: the folder of the device with this id (or `name:<slug>` key); none
/// when it has none. Never by name: twins share one (10 S41).
pub fn dir_of_id<'a>(folders: &'a [FolderEntry], guid_or_key: &str) -> Option<&'a FolderEntry> {
    let key = norm_id(guid_or_key);
    if key.is_empty() {
        return None;
    }
    folder_index(folders).get(&key).map(|&n| &folders[n])
}

/// `store.device_dir` (03 S1, S4, S130): the folder holding the device's id (its own, even
/// when the id looks stale: an unplugged twin must find its own folder, 10 S41), else the
/// folder of the id after the stale-id filter, else a folder named after it (its shown name
/// or its name) whose id is empty or its own, else the folder it would get.
pub fn find_device_dir<'a>(
    folders: &'a [FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> DeviceDir<'a> {
    let index = folder_index(folders);
    // _own_dir: this id and this device's name.
    if !stored_guid_key(guid).is_empty() {
        if let Some(&n) = index.get(&norm_id(&ctx.id_key(name, guid))) {
            let found = &folders[n];
            let shown = ctx.shown_name_of(name, guid);
            if same_name(&found.shown, name) || same_name(&found.shown, &shown) {
                return DeviceDir::Existing(found);
            }
        }
    }
    let filtered = ctx.lookup_guid(name, guid);
    let key = ctx.id_key(name, &filtered);
    if let Some(&n) = index.get(&norm_id(&key)) {
        return DeviceDir::Existing(&folders[n]);
    }
    let shown = folder_name_for(&ctx.shown_name_of(name, &filtered));
    let mut tried: Vec<String> = Vec::new();
    for candidate in [shown.clone(), folder_name_for(name)] {
        if tried.contains(&candidate) {
            continue;
        }
        if let Some(found) = folders
            .iter()
            .find(|f| f.name.to_lowercase() == candidate.to_lowercase())
        {
            // A device known by its name only (no usable id) has no stick to compare: the
            // folder of that name is its own, as before the numbers were compared (03 S109).
            if may_take(found, &key, ctx, guid)
                && (norm_id(&key).starts_with("name:") || fits_stick(found, ctx, guid))
            {
                return DeviceDir::Existing(found);
            }
        }
        tried.push(candidate);
    }
    DeviceDir::New(unique_name(folders, &shown, &key, None))
}

/// For a stick that gets a new folder: the name of a folder it is named after, which it
/// could not take, and why (the folder's stick is plugged in, or the numbers of buttons, axes
/// and hats differ). None when no folder of its name exists, or it could be used.
pub fn why_name_not_used(
    folders: &[FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> Option<(String, &'static str)> {
    let filtered = ctx.lookup_guid(name, guid);
    let key = ctx.id_key(name, &filtered);
    let shown = folder_name_for(&ctx.shown_name_of(name, &filtered));
    for candidate in [shown, folder_name_for(name)] {
        let Some(found) = folders
            .iter()
            .find(|f| f.name.to_lowercase() == candidate.to_lowercase())
        else {
            continue;
        };
        if !may_take(found, &key, ctx, guid) {
            return Some((found.name.clone(), "the folder belongs to another stick"));
        }
        if !norm_id(&key).starts_with("name:") && !fits_stick(found, ctx, guid) {
            let held = norm_id(&found.id);
            let plugged = ctx
                .sticks
                .iter()
                .any(|stick| norm_id(&ctx.id_key(&stick.name, &stick.guid)) == held);
            return Some((
                found.name.clone(),
                if plugged {
                    "the stick of that folder is plugged in"
                } else {
                    "its numbers of buttons, axes and hats differ"
                },
            ));
        }
    }
    None
}

/// The module a connected device uses (`registry.for_device`): the module file in the
/// folder [`find_device_dir`] finds; none when the folder is new or has no module file.
pub fn for_device_in<'a>(
    modules: &'a [Module],
    folders: &[FolderEntry],
    ctx: &DeviceContext,
    name: &str,
    guid: &str,
) -> Option<&'a Module> {
    match find_device_dir(folders, ctx, name, guid) {
        DeviceDir::Existing(folder) => modules.iter().find(|m| m.dir == folder.path),
        DeviceDir::New(_) => None,
    }
}

/// [`for_device_in`] with no connected devices known and the folders of `modules` only.
pub fn for_device<'a>(modules: &'a [Module], name: &str, guid: &str) -> Option<&'a Module> {
    for_device_in(
        modules,
        &folders_of(modules),
        &DeviceContext::default(),
        name,
        guid,
    )
}

// ---- Input modules -------------------------------------------------------------------------

/// A device the joystick driver lists now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub guid: String,
    pub name: String,
}

/// What the gate is built from besides the module files.
#[derive(Clone, Debug, Default)]
pub struct GateSources {
    /// Connected sticks (vJoy devices left out: `device_initialization.physical_devices`).
    pub sticks: Vec<ConnectedDevice>,
    /// Connected vJoy devices: (vJoy number, device id).
    pub vjoys: Vec<(u32, String)>,
    /// vJoy numbers the profile reads back as an input (`settings.vjoy_as_input`).
    pub vjoy_as_input: BTreeSet<u32>,
    /// The name the driver gives each vJoy ("vJoy Device"); missing: "vJoy Device".
    pub vjoy_names: BTreeMap<u32, String>,
    /// Device id -> stored twin name ("<name> (2)"): the folder lookup's twin names.
    pub twins: HashMap<String, String>,
    /// Device id -> the user's alias: the folder lookup's aliases.
    pub aliases: HashMap<String, String>,
    /// A connected stick's (guid key) buttons, axes and hats in number.
    pub counts: HashMap<String, (usize, usize, usize)>,
    /// A connected stick's (guid key) axis ids, in the driver's order.
    pub axis_ids: HashMap<String, Vec<u32>>,
}

impl GateSources {
    /// What the device-folder lookup knows of the connected devices.
    pub fn context(&self) -> DeviceContext {
        DeviceContext {
            sticks: self.sticks.clone(),
            vjoys: self
                .vjoys
                .iter()
                .map(|(vjoy_id, guid)| ConnectedVJoy {
                    vjoy_id: *vjoy_id,
                    guid: guid.clone(),
                    name: self
                        .vjoy_names
                        .get(vjoy_id)
                        .cloned()
                        .unwrap_or_else(|| "vJoy Device".to_owned()),
                })
                .collect(),
            twins: self.twins.clone(),
            aliases: self.aliases.clone(),
            counts: self.counts.clone(),
            axis_ids: self.axis_ids.clone(),
        }
    }
}

/// The claim check between the hardware and the wiring (`InputModuleRuntime._gate`,
/// `gate.should_forward`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputGate {
    claims: HashMap<String, Claim>,
    dest: HashSet<String>,
    passthrough: HashSet<String>,
}

/// Devices whose inputs pass without a claim: OSC and the Logical Device
/// (`runtime.always_forwarded`, 03 S90b).
pub fn always_forwarded() -> HashSet<String> {
    [UUID_OSC, UUID_LOGICAL_DEVICE]
        .into_iter()
        .map(guid_key)
        .collect()
}

impl InputGate {
    /// `InputModuleRuntime._read_gate` with the folders of `modules` only.
    pub fn build(modules: &[Module], sources: &GateSources) -> Self {
        Self::build_with(modules, &folders_of(modules), sources)
    }

    /// `InputModuleRuntime._read_gate`: the modules bound to a device not connected keep
    /// their claims (an output one blocks its device, unless it is a vJoy read back as an
    /// input); each connected stick uses the module [`for_device_in`] finds, and only that.
    pub fn build_with(modules: &[Module], folders: &[FolderEntry], sources: &GateSources) -> Self {
        let ctx = sources.context();
        let mut claims = HashMap::new();
        let mut dest = HashSet::new();
        let mut passthrough = always_forwarded();
        passthrough.extend(
            sources
                .vjoys
                .iter()
                .filter(|(id, _)| sources.vjoy_as_input.contains(id))
                .map(|(_, guid)| guid_key(guid))
                .filter(|k| !k.is_empty()),
        );
        let connected: HashSet<String> = sources.sticks.iter().map(|s| guid_key(&s.guid)).collect();
        for module in modules {
            let guid = guid_key(&module.bound_guid);
            if guid.is_empty() || connected.contains(&guid) {
                continue;
            }
            if !module.is_output() {
                claims.insert(guid, module.claim.clone());
            } else if sources
                .vjoy_as_input
                .contains(&vjoy_id_from_name(&module.name))
            {
                passthrough.insert(guid);
            } else {
                dest.insert(guid);
            }
        }
        for stick in &sources.sticks {
            let guid = guid_key(&stick.guid);
            if guid.is_empty() || passthrough.contains(&guid) || stick.name.is_empty() {
                continue;
            }
            let Some(module) = for_device_in(modules, folders, &ctx, &stick.name, &stick.guid)
            else {
                continue;
            };
            if module.is_output() {
                dest.insert(guid);
            } else {
                claims.insert(guid, module.claim.clone());
            }
        }
        Self {
            claims,
            dest,
            passthrough,
        }
    }

    /// `gate.should_forward`: whether this input may enter the wiring.
    pub fn allows(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        let key = guid_key(device_guid);
        if key.is_empty() {
            return false;
        }
        if self.passthrough.contains(&key) {
            return true;
        }
        if self.dest.contains(&key) {
            return false;
        }
        let claim = self.claims.get(&key);
        match (kind_of(input_type), id) {
            (
                Some(Kind::Key),
                InputId::Key {
                    scan_code,
                    extended,
                },
            ) => claim_allows_key(claim, *scan_code, *extended),
            (Some(Kind::Key), InputId::Index(n)) => {
                claim_allows_key(claim, n & 0xFFFF, n >> 16 == 1)
            }
            (Some(kind), InputId::Index(n)) => claim.is_some_and(|c| c.allows(kind, *n)),
            _ => false,
        }
    }

    /// The claim of a device's input module, if it has one.
    pub fn claim(&self, device_guid: &str) -> Option<&Claim> {
        self.claims.get(&guid_key(device_guid))
    }
}

// ---- Notices and trace taps ----------------------------------------------------------------

/// Something the module layer tells the program to show (the app shows it; no UI here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// `signal.display_error(title, detail)`: a vJoy another program holds
    /// (`output._open_vjoy`), told once per Run per device.
    Error { title: String, detail: String },
    /// `signal.cantSendChanged` (`output.notify_cant_send`): what can't be sent may have
    /// changed (claims saved, a vJoy turned off or back on, Run started or stopped). It
    /// may come many times in a burst; the claim cache is already dropped. The app sends
    /// it on once per burst on its main thread, as Python's notice does, and also calls
    /// [`OutputModule::notify_cant_send`] for the program's own signals: configChanged,
    /// profileChanged, oscServerSettingsChanged, oscDeviceReloaded, logicalDeviceModified,
    /// logicalDeviceReloaded, a device change.
    CantSendChanged,
}

/// Where the program wants [`Notice`]s sent. Called outside every lock of the module layer.
pub type NoticeSink = Arc<dyn Fn(&Notice) + Send + Sync>;

/// A ticked input's name for the trace's control column (Python `trace.control_label`:
/// the short device name plus "X Axis" / "Button n" / "Hat n"); the app knows the names.
pub type ControlLabeler = Arc<dyn Fn(trace::DeviceKey, trace::Kind, u32) -> String + Send + Sync>;

/// `trace.control_label` with no labeler set: the device by the one rule's own steps that
/// need no live state (a built-in's name, else its id), then the control ("<id> Z Axis").
pub fn default_control_label(device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
    let id = trace::uuid_text(device);
    let control = crate::references::control_word(&id, kind.text(), &index.to_string());
    let name = crate::references::builtin_name(&id).map_or(id, str::to_owned);
    format!("{name} {control}")
}

/// The program's control names, for output that has no module of its own to ask (the mouse):
/// the latest [`TraceTap::set_labeler`].
static GLOBAL_LABELER: Mutex<Option<ControlLabeler>> = Mutex::new(None);

/// The control column for the current input when the caller has no tap: the program's names,
/// else [`default_control_label`].
pub fn global_control_label(device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
    let labeler = lock(&GLOBAL_LABELER).clone();
    labeler.map_or_else(
        || default_control_label(device, kind, index),
        |l| l(device, kind, index),
    )
}

/// The tracer and control names the module layer's trace lines use; clones share it.
/// Without [`TraceTap::set_tracer`] the program's own tracer ([`trace::global`]).
#[derive(Clone, Default)]
pub struct TraceTap {
    inner: Arc<Mutex<TapState>>,
}

#[derive(Default)]
struct TapState {
    tracer: Option<Tracer>,
    labeler: Option<ControlLabeler>,
}

impl TraceTap {
    pub fn set_tracer(&self, tracer: Tracer) {
        lock(&self.inner).tracer = Some(tracer);
    }

    pub fn set_labeler(&self, labeler: ControlLabeler) {
        *lock(&GLOBAL_LABELER) = Some(Arc::clone(&labeler));
        lock(&self.inner).labeler = Some(labeler);
    }

    /// The tracer: the one set, else the program's own.
    pub(crate) fn tracer(&self) -> Tracer {
        lock(&self.inner)
            .tracer
            .clone()
            .unwrap_or_else(|| trace::global().clone())
    }

    /// The control column for a stick input (the one set, else [`default_control_label`]).
    pub(crate) fn label(&self, device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
        let labeler = lock(&self.inner).labeler.clone();
        labeler.map_or_else(
            || default_control_label(device, kind, index),
            |l| l(device, kind, index),
        )
    }

    /// Runs `f` with the tracer (never while a lock is held).
    fn with<R>(&self, f: impl FnOnce(&Tracer, &ControlLabeler) -> R) -> R {
        let (tracer, labeler) = {
            let state = lock(&self.inner);
            (state.tracer.clone(), state.labeler.clone())
        };
        let labeler = labeler.unwrap_or_else(|| Arc::new(default_control_label));
        match &tracer {
            Some(t) => f(t, &labeler),
            None => f(trace::global(), &labeler),
        }
    }
}

// ---- The input modules at run time ---------------------------------------------------------

/// What a reload reads again: the program gives the folder, the connected devices as they
/// are now, and the older program data's curves.
#[derive(Clone)]
struct Configured {
    folder: PathBuf,
    sources: Arc<dyn Fn() -> GateSources + Send + Sync>,
    fallback: Option<CalibrationFallback>,
}

/// The input modules as the input thread uses them: the gate and the curves, swapped whole
/// at a reload so a reader never sees half of one (`InputModuleRuntime.reload`).
#[derive(Clone, Default)]
pub struct InputModules {
    current: Arc<Mutex<Arc<(InputGate, Calibrations)>>>,
    configured: Arc<Mutex<Option<Configured>>>,
    /// Axes that have had a value since the program started (`Axis.seen`).
    seen: Arc<Mutex<HashSet<(String, u32)>>>,
    tap: TraceTap,
}

impl InputModules {
    pub fn new() -> Self {
        Self::default()
    }

    /// The tracer and control names for the dropped-input line.
    pub fn trace_tap(&self) -> &TraceTap {
        &self.tap
    }

    /// Reads the module files in `folder` again (`reload`, `_init_joysticks`).
    pub fn reload(
        &self,
        folder: &Path,
        sources: &GateSources,
        fallback: Option<CalibrationFallback>,
    ) {
        let modules = read_modules(folder);
        let folders = read_folders(folder);
        let gate = InputGate::build_with(&modules, &folders, sources);
        let curves = Calibrations::build_with(&modules, &folders, &sources.context(), fallback);
        *lock(&self.current) = Arc::new((gate, curves));
    }

    /// Tells the module layer what the program's reload triggers re-read: the modules
    /// `folder`, the connected devices (asked again at every reload) and the older program
    /// data's curves. Reads once now (`InputModuleRuntime.__init__` ends with `reload()`).
    pub fn configure(
        &self,
        folder: &Path,
        sources: Arc<dyn Fn() -> GateSources + Send + Sync>,
        fallback: Option<CalibrationFallback>,
    ) {
        *lock(&self.configured) = Some(Configured {
            folder: folder.to_path_buf(),
            sources,
            fallback,
        });
        self.reload_configured();
    }

    /// Reads everything again as [`InputModules::configure`] said (what Python's `reload`
    /// slot does); false before `configure`.
    pub fn reload_configured(&self) -> bool {
        let Some(configured) = lock(&self.configured).clone() else {
            return false;
        };
        let sources = (configured.sources)();
        self.reload(&configured.folder, &sources, configured.fallback);
        true
    }

    /// `signal.configChanged`: a setting or the older program data changed.
    pub fn on_config_changed(&self) -> bool {
        self.reload_configured()
    }

    /// `signal.profileChanged`: the profile changed (its vJoy read-back settings).
    pub fn on_profile_changed(&self) -> bool {
        self.reload_configured()
    }

    /// `EventListener().device_change_event`: a stick was plugged in or removed (even with
    /// device changes set to Ignore it gets its module's claims).
    pub fn on_device_change(&self) -> bool {
        self.reload_configured()
    }

    fn snapshot(&self) -> Arc<(InputGate, Calibrations)> {
        Arc::clone(&lock(&self.current))
    }

    /// A raw axis value of the device as -1..1, calibrated (before the gate, as Python).
    /// The axis counts as seen from now on.
    pub fn calibrate(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        lock(&self.seen).insert((guid_key(device_guid), axis));
        self.snapshot().1.apply(device_guid, axis, raw)
    }

    /// A raw axis value as -1..1 with the device's curve, for a reader that is not an input
    /// event: the axis does not count as seen (the out-of-step watch's poll, 01 S150).
    pub fn calibrated(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        self.snapshot().1.apply(device_guid, axis, raw)
    }

    /// `EventListener.axis_value`'s first read: an axis that has not moved since the
    /// program started is read from the driver once (a throttle resting at 80% is not
    /// centre, D-02-Q7). `Some(calibrated value)` the first time, for the caller to keep
    /// as the axis's value; `None` once the axis has had a value. `read_raw` asks the
    /// driver (`dill.get_axis`).
    pub fn first_axis_read(
        &self,
        device_guid: &str,
        axis: u32,
        read_raw: impl FnOnce() -> i64,
    ) -> Option<f64> {
        if !lock(&self.seen).insert((guid_key(device_guid), axis)) {
            return None;
        }
        Some(self.snapshot().1.apply(device_guid, axis, read_raw()))
    }

    /// Whether the axis has had a value (`Axis.seen`).
    pub fn axis_seen(&self, device_guid: &str, axis: u32) -> bool {
        lock(&self.seen).contains(&(guid_key(device_guid), axis))
    }

    /// Forgets which axes have had a value (the input state was built new).
    pub fn forget_seen(&self) {
        lock(&self.seen).clear();
    }

    /// Whether the input's module passes it (`InputModuleRuntime.allows`).
    pub fn allows(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        self.snapshot().0.allows(device_guid, input_type, id)
    }

    /// `InputModuleRuntime._on_hid`: whether a joystick event may enter the wiring; a
    /// ticked input that is dropped is traced ("not claimed, dropped", D-01-TRACE). Other
    /// event types are neither passed nor traced here.
    pub fn forward_joystick(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        let kind = match input_type {
            InputType::JoystickAxis => trace::Kind::Axis,
            InputType::JoystickButton => trace::Kind::Button,
            InputType::JoystickHat => trace::Kind::Hat,
            _ => return false,
        };
        if self.allows(device_guid, input_type, id) {
            return true;
        }
        if let (InputId::Index(index), Some(device)) = (id, trace::parse_uuid(device_guid)) {
            self.tap.with(|tracer, labeler| {
                tracer.wiring(device, kind, *index, "not claimed, dropped", || {
                    labeler(device, kind, *index)
                });
            });
        }
        false
    }

    pub fn gate(&self) -> InputGate {
        self.snapshot().0.clone()
    }

    /// The user's name for an axis of a claimed device ("" when none): from the claims in
    /// memory, no file read, so a trace line may ask it on the input thread.
    pub fn axis_custom_name(&self, device_guid: &str, axis: u32) -> String {
        self.snapshot()
            .0
            .claim(device_guid)
            .map(|claim| claim.friendly(Kind::Axis, axis))
            .unwrap_or_default()
    }
}

/// `gate.dest_last_change`: the first output change worth showing on a Status card's last
/// line: a button that went on (above 0.5 from at most 0.5, a missing one counting as 0),
/// else an axis or hat that moved more than 0.04. None while either state is empty.
pub fn dest_last_change(
    previous: &[(Kind, u32, f64)],
    current: &[(Kind, u32, f64)],
) -> Option<(Kind, u32)> {
    const AXIS_EPS: f64 = 0.04;
    if previous.is_empty() || current.is_empty() {
        return None;
    }
    let was = |kind: Kind, id: u32| {
        previous
            .iter()
            .find(|(k, i, _)| *k == kind && *i == id)
            .map(|(_, _, v)| *v)
    };
    for &(kind, id, value) in current {
        if kind == Kind::Button && value > 0.5 && was(kind, id).unwrap_or(0.0) <= 0.5 {
            return Some((kind, id));
        }
    }
    for &(kind, id, value) in current {
        if matches!(kind, Kind::Axis | Kind::Hat) {
            if let Some(old) = was(kind, id) {
                if (value - old).abs() > AXIS_EPS {
                    return Some((kind, id));
                }
            }
        }
    }
    None
}

// ---- The output module ---------------------------------------------------------------------

/// Why a vJoy device didn't open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Another program holds it.
    Busy(String),
    Failed(String),
}

/// vJoy devices as the output module drives them (the app implements it over
/// `drivers::vjoy_output::VJoyOutput`).
pub trait VJoyDevices: Send + Sync {
    /// The driver lists (has set up) device `vjoy_id` now (`vjoy.device_exists`).
    fn listed(&self, vjoy_id: u32) -> bool;
    /// The program's device list has this vJoy as an output
    /// (`device_initialization.output_vjoy_devices`, what `registry.resolve_vjoy_id`
    /// reads); the driver can have turned it off since (`listed`). Default: `listed`.
    fn in_device_list(&self, vjoy_id: u32) -> bool {
        self.listed(vjoy_id)
    }
    /// The vJoy number of the device with this id, when it is a vJoy device.
    fn vjoy_of_guid(&self, guid: &str) -> Option<u32>;
    /// Takes the device for the program, at rest.
    fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError>;
    /// Puts the device at rest and gives it back.
    fn relinquish(&self, vjoy_id: u32);
    /// The held device has this control (`output._has`).
    fn has(&self, vjoy_id: u32, kind: Kind, id: u32) -> bool;
    fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String>;
    /// What the held device's control holds now.
    fn value(&self, vjoy_id: u32, kind: Kind, id: u32) -> Option<InputValue>;
    /// Another program holds the device: its status is busy and the owner isn't this
    /// process (`vjoy.held_by_another_program`).
    fn held_elsewhere(&self, _vjoy_id: u32) -> bool {
        false
    }
    /// Sends what the device holds again (the keep-alive, `VJoy.reset`).
    fn refresh(&self, vjoy_id: u32) -> Result<(), String>;
    /// The vJoy driver is installed and running (`output.vjoy_driver_found`). A vJoy the
    /// driver doesn't list is called "not available" only while it is (`output._open_vjoy`);
    /// without the driver the open is tried and its failure said.
    fn driver_found(&self) -> bool {
        true
    }
    /// The id of the axis at this place in the device's axis list (1 = the first axis),
    /// `None` when it has none (`dev.is_axis_valid(linear_index=)`, `dev.axis_id`): axes
    /// can be sparse (1, 2, 6). Asked only for a held device.
    fn axis_at(&self, _vjoy_id: u32, _linear_index: u32) -> Option<u32> {
        None
    }
    /// The program still owns the device it holds (`VJoy.is_owned`); false when another
    /// program took it.
    fn owned(&self, _vjoy_id: u32) -> bool {
        true
    }
}

/// Xbox 360 pads (the app implements it over `drivers::xbox_output::XboxOutput` and
/// `drivers::xbox_pad`). No claims: every control passes.
pub trait XboxPads: Send + Sync {
    /// Sets one control of the pad, plugging it in first when needed (`XboxPad.apply`).
    fn apply(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> Result<(), String>;
    /// The pads plugged in now.
    fn plugged(&self) -> Vec<u32>;
    /// The 0-based XInput user index the bus gave a plugged pad; `None` when the pad is not
    /// plugged in or the bus has none for it (`XboxPad.user_index`). Never plugs a pad in.
    fn user_index(&self, pad_id: u32) -> Option<u32>;
    /// Unplugs every pad.
    fn remove_all(&self);
}

/// What a vJoy write came to (the trace's words, `output._write_vjoy`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    Written,
    NotRunning,
    NotClaimed,
    /// The device is turned off, or has no such control.
    Missing(String),
    Failed(String),
}

#[derive(Default)]
struct OutputState {
    claims_at: Option<Duration>,
    vjoy_claims: BTreeMap<u32, Claim>,
    vjoy_names: BTreeMap<u32, String>,
    /// The output module that drives each vJoy device (`output._vjoy_modules`).
    vjoy_modules: BTreeMap<u32, Module>,
    /// Each pad with its own Xbox output module, and that module's name (the first one
    /// read for the pad, `output._xbox_modules`).
    xbox_pads: BTreeMap<u32, String>,
    sending: bool,
    keep_alive_on: bool,
    scope: Option<RunScope>,
    held: BTreeSet<u32>,
    last_active: BTreeMap<u32, Duration>,
    failed_at: BTreeMap<u32, Duration>,
    vjoy_off: BTreeSet<u32>,
    told_busy: BTreeSet<u32>,
    blocked: HashSet<String>,
    next_token: u64,
    keep_alive: BTreeMap<u32, (u64, ActionTimer)>,
    last_write_at: Option<Duration>,
    /// Who holds each vJoy button through Map to vJoy.
    holds: ButtonHolds,
    /// Who holds each vJoy hat direction and axis end through Map to vJoy from a button
    /// (05 S185, S186).
    values: ValueHolds,
    /// Why a vJoy device couldn't be opened; not for one another program uses or one the
    /// driver doesn't list. Empty while the driver works.
    open_failed: BTreeMap<u32, String>,
    /// Buttons and hats pressed since the viewer last read, per vJoy (`vjoy_taps`).
    taps: BTreeMap<u32, Taps>,
}

/// "Pressed since last read" marks of one vJoy: a fixed bitmap, no allocation per write
/// (D-02-VIEWER-QUICK-TAP). Bit n-1 is button n (1..=128) or hat n (1..=32).
#[derive(Default, Clone, Copy)]
struct Taps {
    buttons: u128,
    hats: u32,
}

impl Taps {
    fn mark(&mut self, write: VJoyWrite) {
        match write {
            VJoyWrite::Button(n @ 1..=128, true) => self.buttons |= 1u128 << (n - 1),
            VJoyWrite::Hat(n @ 1..=32, d) if d != HatDirection::Center => {
                self.hats |= 1u32 << (n - 1);
            }
            _ => {}
        }
    }
}

/// The output module (`gremlin/modules/output.py`): actions write through it (it is the
/// [`VJoyWriter`] and [`XboxWriter`] the app hands to `Outputs`), it reaches the drivers.
/// Clones share it.
#[derive(Clone)]
pub struct OutputModule {
    vjoy: Arc<dyn VJoyDevices>,
    xbox: Arc<dyn XboxPads>,
    clock: Arc<dyn Clock>,
    folder: PathBuf,
    state: Arc<Mutex<OutputState>>,
    notices: Arc<Mutex<Option<NoticeSink>>>,
    tap: TraceTap,
}

impl OutputModule {
    /// The module files are read from `modules_folder`.
    pub fn new(
        vjoy: Arc<dyn VJoyDevices>,
        xbox: Arc<dyn XboxPads>,
        clock: Arc<dyn Clock>,
        modules_folder: &Path,
    ) -> Self {
        Self {
            vjoy,
            xbox,
            clock,
            folder: modules_folder.to_path_buf(),
            state: Arc::default(),
            notices: Arc::default(),
            tap: TraceTap::default(),
        }
    }

    /// Where the busy-vJoy and can't-send notices go (none: they are dropped).
    pub fn set_notice_sink(&self, sink: NoticeSink) {
        *lock(&self.notices) = Some(sink);
    }

    /// The tracer and control names for the OUTPUT and keep-alive lines.
    pub fn trace_tap(&self) -> &TraceTap {
        &self.tap
    }

    fn notify(&self, notice: &Notice) {
        let sink = lock(&self.notices).clone();
        if let Some(sink) = sink {
            sink(notice);
        }
    }

    /// `output.notify_cant_send`: what can't be sent may have changed. The claim cache is
    /// dropped (readers see the new claims) and [`Notice::CantSendChanged`] goes out.
    pub fn notify_cant_send(&self) {
        lock(&self.state).claims_at = None;
        self.notify(&Notice::CantSendChanged);
    }

    /// The Keep vJoy devices awake option (`global/vjoy/keep-alive`, off by default); read
    /// when a device is opened, so a change applies at the next Run start.
    pub fn set_keep_alive(&self, on: bool) {
        lock(&self.state).keep_alive_on = on;
    }

    fn now(&self) -> Duration {
        self.clock.monotonic()
    }

    fn log_once(state: &mut OutputState, key: String, message: &str) {
        if state.blocked.insert(key) {
            log::warn!(target: "system", "{message}");
        }
    }

    /// Reads every output module again now (`output.refresh`): on activation and after a
    /// save; a module file saved or deleted may change what can't be sent, so the notice
    /// goes out too.
    pub fn refresh(&self) {
        self.refresh_claims();
        self.notify_cant_send();
    }

    /// `output._refresh_claims(force=True)`.
    fn refresh_claims(&self) {
        let modules = read_modules(&self.folder);
        let mut claims = BTreeMap::new();
        let mut names = BTreeMap::new();
        let mut vjoy_modules = BTreeMap::new();
        let mut pads = BTreeMap::new();
        for module in modules.iter().filter(|m| m.is_output()) {
            if is_gremlin_xbox_name(&module.name) {
                pads.entry(xbox_pad_of(&module.name))
                    .or_insert_with(|| module.name.clone());
                continue;
            }
            let vjoy_id = self.resolve_vjoy_id(&module.name, &module.bound_guid);
            if vjoy_id != 0 && !claims.contains_key(&vjoy_id) {
                claims.insert(vjoy_id, module.claim.clone());
                names.insert(vjoy_id, module.name.clone());
                vjoy_modules.insert(vjoy_id, module.clone());
            }
        }
        let now = self.now();
        let mut state = lock(&self.state);
        state.vjoy_claims = claims;
        state.vjoy_names = names;
        state.vjoy_modules = vjoy_modules;
        state.xbox_pads = pads;
        state.claims_at = Some(now);
    }

    fn refresh_if_old(&self) {
        let at = lock(&self.state).claims_at;
        if at.is_none_or(|at| self.now().saturating_sub(at) >= CLAIM_TTL) {
            self.refresh_claims();
        }
    }

    /// `registry.resolve_vjoy_id`: the bound vJoy device, else the number in the name when
    /// that vJoy exists; 0 when neither.
    fn resolve_vjoy_id(&self, name: &str, bound_guid: &str) -> u32 {
        if !guid_key(bound_guid).is_empty() {
            if let Some(id) = self.vjoy.vjoy_of_guid(bound_guid) {
                return id;
            }
        }
        let guess = vjoy_id_from_name(name);
        if guess != 0 && self.vjoy.in_device_list(guess) {
            guess
        } else {
            0
        }
    }

    /// The claim of the output module that drives this vJoy (`output.vjoy_claim`).
    pub fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.refresh_if_old();
        lock(&self.state)
            .vjoy_claims
            .get(&vjoy_id)
            .cloned()
            .unwrap_or_default()
    }

    /// The vJoy output modules, one per vJoy device, by vJoy number, read fresh: (vJoy
    /// number, module name, claim) (`output.vjoy_modules`).
    pub fn vjoy_module_claims(&self) -> Vec<(u32, String, Claim)> {
        self.refresh_claims();
        let state = lock(&self.state);
        state
            .vjoy_claims
            .iter()
            .map(|(id, claim)| {
                let name = state.vjoy_names.get(id).cloned().unwrap_or_default();
                (*id, name, claim.clone())
            })
            .collect()
    }

    /// Name of the output module that drives this vJoy ("" when none).
    pub fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.refresh_if_old();
        lock(&self.state)
            .vjoy_names
            .get(&vjoy_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn vjoy_allows(&self, vjoy_id: u32, kind: Kind, id: u32) -> bool {
        self.vjoy_claim(vjoy_id).allows(kind, id)
    }

    /// The vJoy output modules themselves, one per vJoy device, by vJoy number, read fresh
    /// (`output.vjoy_modules`; [`Self::vjoy_modules`] gives their names and claims).
    pub fn vjoy_module_objects(&self) -> Vec<(u32, Module)> {
        self.refresh_claims();
        lock(&self.state)
            .vjoy_modules
            .iter()
            .map(|(id, module)| (*id, module.clone()))
            .collect()
    }

    /// The pads that are sent to: 1 to the highest pad with its own Xbox output module;
    /// pad 1 is always on (`output.xbox_pads_on`, D-XBOX-PADS).
    pub fn xbox_pads_on(&self) -> Vec<u32> {
        self.refresh_if_old();
        let count = lock(&self.state)
            .xbox_pads
            .keys()
            .max()
            .copied()
            .unwrap_or(1);
        (1..=count.max(1)).collect()
    }

    /// A pad as the Map to Xbox editor names it: its Xbox output module's name, else its
    /// name to be (`output.xbox_pad_label`).
    pub fn xbox_pad_label(&self, pad: u32) -> String {
        self.refresh_if_old();
        let name = lock(&self.state).xbox_pads.get(&pad).cloned();
        name.unwrap_or_else(|| xbox_pad_name(pad))
    }

    /// Gremlin holds this vJoy now (`output.vjoy_held`).
    pub fn vjoy_held(&self, vjoy_id: u32) -> bool {
        lock(&self.state).held.contains(&vjoy_id)
    }

    /// The vJoy devices Gremlin holds now, in order (`output.held_vjoy_ids`, for Screen Saver
    /// Mode's wake line).
    pub fn held_vjoy_ids(&self) -> Vec<u32> {
        lock(&self.state).held.iter().copied().collect()
    }

    /// The Xbox pads Gremlin has plugged in now, in order (`output.plugged_xbox_pads`).
    pub fn plugged_xbox_pads(&self) -> Vec<u32> {
        let mut pads = self.xbox.plugged();
        pads.sort_unstable();
        pads
    }

    /// The XInput slot (1 to 4) the bus gave Xbox pad `pad`, or `None` when the pad is not
    /// plugged in or has no slot yet. Never plugs a pad in (`output.xbox_slot`, 02 S105, S106).
    pub fn xbox_slot(&self, pad: u32) -> Option<u32> {
        // ViGEm's user index is XInput's 0-based dwUserIndex; slots are 1 to 4.
        self.xbox.user_index(pad).filter(|&i| i <= 3).map(|i| i + 1)
    }

    /// True when the program opened this vJoy device and no longer owns it (another program
    /// took it). A device not opened yet is not lost: the next write opens it
    /// (`output.vjoy_lost`, 05 S83).
    pub fn vjoy_lost(&self, vjoy_id: u32) -> bool {
        self.vjoy_held(vjoy_id) && !self.vjoy.owned(vjoy_id)
    }

    /// Seconds since the program last wrote to vJoy or an Xbox pad (`last_write_age_s`).
    pub fn last_write_age(&self) -> Option<Duration> {
        let at = lock(&self.state).last_write_at?;
        Some(self.now().saturating_sub(at))
    }

    fn note_write(&self, state: &mut OutputState) {
        state.last_write_at = Some(self.now());
    }

    /// Run start (`CodeRunner._start`: `output.refresh`, then `open_claimed_vjoy`, 06 S106):
    /// sending is on, the keep-alive timers go on `scope`. Returns the vJoy devices opened.
    pub fn run_started(&self, scope: RunScope) -> Vec<u32> {
        {
            let mut state = lock(&self.state);
            state.sending = true;
            state.scope = Some(scope);
        }
        self.refresh();
        let claimed: Vec<u32> = lock(&self.state)
            .vjoy_claims
            .iter()
            .filter(|(_, c)| !(c.axes.is_empty() && c.buttons.is_empty() && c.hats.is_empty()))
            .map(|(id, _)| *id)
            .collect();
        claimed
            .into_iter()
            .filter(|&id| self.open_vjoy(id))
            .collect()
    }

    /// `output.reset_vjoy`: every vJoy device Gremlin holds is released at rest (the device
    /// list does it when the vJoy devices themselves changed); keep-alives end. Xbox pads stay.
    pub fn reset_vjoy(&self) {
        let (timers, held) = {
            let mut state = lock(&self.state);
            let timers: Vec<ActionTimer> = std::mem::take(&mut state.keep_alive)
                .into_values()
                .map(|(_, t)| t)
                .collect();
            let held: Vec<u32> = std::mem::take(&mut state.held).into_iter().collect();
            state.holds.clear();
            state.values.clear();
            state.taps.clear();
            (timers, held)
        };
        for timer in timers {
            timer.cancel();
        }
        for &id in &held {
            self.vjoy.relinquish(id);
        }
        if !held.is_empty() {
            // Releasing a device counts as a write (12 S42).
            self.note_write(&mut lock(&self.state));
        }
        // Released at rest (06 S17): the rest counts as written (S86-S87).
        self.tap.with(|tracer, _| tracer.rested(&held));
    }

    /// After Stop's steps (`output.reset_drivers`): keep-alives end, every held vJoy is
    /// released at rest, every Xbox pad unplugged, the blocked log cleared; nothing more is
    /// sent (06 S4, S17).
    pub fn run_stopped(&self) {
        let (timers, held) = {
            let mut state = lock(&self.state);
            let timers: Vec<ActionTimer> = std::mem::take(&mut state.keep_alive)
                .into_values()
                .map(|(_, t)| t)
                .collect();
            let held: Vec<u32> = std::mem::take(&mut state.held).into_iter().collect();
            state.taps.clear();
            (timers, held)
        };
        for timer in timers {
            timer.cancel();
        }
        for &id in &held {
            self.vjoy.relinquish(id);
        }
        if !held.is_empty() {
            // Released at rest (06 S17): the rest counts as written for the out-of-step
            // watch (S86-S87), else Stop reads as OUT OF STEP (`output.reset_vjoy`).
            self.tap.with(|tracer, _| tracer.rested(&held));
        }
        let plugged = !self.xbox.plugged().is_empty();
        self.xbox.remove_all();
        let was_off = {
            let mut state = lock(&self.state);
            if !held.is_empty() || plugged {
                // Releasing a device and removing a pad count as writes (12 S42).
                self.note_write(&mut state);
            }
            state.last_active.clear();
            state.blocked.clear();
            state.failed_at.clear();
            state.open_failed.clear();
            state.told_busy.clear();
            let was_off = !state.vjoy_off.is_empty();
            state.vjoy_off.clear();
            state.sending = false;
            state.scope = None;
            was_off
        };
        if was_off {
            self.notify_cant_send();
        }
    }

    /// Opens the device for Gremlin if it isn't held (`output._open_vjoy`); false if that
    /// fails. After a failure it is tried again every few seconds, not on every write.
    /// A held device arms its keep-alive when the option is on and none is alive (the
    /// option applies at the next write or Run start).
    fn open_vjoy(&self, vjoy_id: u32) -> bool {
        if self.vjoy_held(vjoy_id) {
            self.arm_keep_alive(vjoy_id, None, KEEP_ALIVE);
            return true;
        }
        if self.vjoy.driver_found() && !self.vjoy.listed(vjoy_id) {
            // Turned off in the vJoy configuration tool: never asked to open (the driver
            // logs each try); said once per Run (06 S47).
            let newly_off = {
                let mut state = lock(&self.state);
                state.open_failed.remove(&vjoy_id);
                state.vjoy_off.insert(vjoy_id)
            };
            if newly_off {
                self.notify_cant_send();
            }
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-off {vjoy_id}"),
                &format!(
                    "Output blocked: vJoy {vjoy_id} is not available (the vJoy driver doesn't list it)."
                ),
            );
            return false;
        }
        let now = self.now();
        let back_on = lock(&self.state).vjoy_off.remove(&vjoy_id);
        if back_on {
            self.notify_cant_send();
        }
        if lock(&self.state)
            .failed_at
            .get(&vjoy_id)
            .is_some_and(|&at| now.saturating_sub(at) < VJOY_RETRY)
        {
            return false;
        }
        match self.vjoy.acquire(vjoy_id) {
            Ok(()) => {
                let mut state = lock(&self.state);
                if state.failed_at.remove(&vjoy_id).is_some() {
                    log::info!(target: "system", "vJoy {vjoy_id} opened");
                }
                state.open_failed.remove(&vjoy_id);
                state.held.insert(vjoy_id);
                state.last_active.insert(vjoy_id, now);
                // Acquiring a device counts as a write (12 S42).
                self.note_write(&mut state);
                drop(state);
                self.arm_keep_alive(vjoy_id, None, KEEP_ALIVE);
                true
            }
            Err(error) => {
                let tell = {
                    let mut state = lock(&self.state);
                    state.failed_at.insert(vjoy_id, now);
                    let message = match &error {
                        OpenError::Busy(_) => format!(
                            "vJoy {vjoy_id} is in use by another program. Its outputs won't move until that program lets it go."
                        ),
                        OpenError::Failed(text) => format!("vJoy {vjoy_id} unavailable: {text}"),
                    };
                    Self::log_once(&mut state, format!("vjoy-open {vjoy_id}"), &message);
                    if matches!(error, OpenError::Failed(_)) {
                        state.open_failed.insert(vjoy_id, message);
                    } else {
                        state.open_failed.remove(&vjoy_id);
                    }
                    matches!(error, OpenError::Busy(_)) && state.told_busy.insert(vjoy_id)
                };
                if tell {
                    self.notify(&Notice::Error {
                        title: format!("vJoy {vjoy_id} is in use by another program."),
                        detail: "Its outputs won't move until that program lets it go.".to_owned(),
                    });
                }
                false
            }
        }
    }

    /// A busy vJoy was told about this Run (the window's notice reads it).
    pub fn vjoy_busy_told(&self, vjoy_id: u32) -> bool {
        lock(&self.state).told_busy.contains(&vjoy_id)
    }

    /// Sends a value to a claimed vJoy output (`output.write_vjoy`), whoever holds it: a
    /// button let go here is let go for its holders too.
    pub fn write_vjoy_outcome(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        {
            let mut state = lock(&self.state);
            if let VJoyWrite::Button(button, false) = write {
                state.holds.overrule(vjoy_id, button);
            }
            state.values.overrule(vjoy_id, write);
        }
        self.send_vjoy(vjoy_id, write)
    }

    /// Map to vJoy's hat direction or axis end from a button
    /// ([`VJoyWriter::hold_vjoy_value`]). The state lock is never held over the write.
    fn hold_value(&self, vjoy_id: u32, hold: VJoyHold, source: u64, pressed: bool) -> bool {
        let write = {
            let mut state = lock(&self.state);
            if pressed {
                Some(state.values.press(vjoy_id, hold, source))
            } else {
                state.values.release(vjoy_id, hold, source)
            }
        };
        let Some(write) = write else {
            return true;
        };
        let written = self.send_vjoy(vjoy_id, write) == WriteOutcome::Written;
        if pressed && !written {
            lock(&self.state).values.unpress(vjoy_id, hold, source);
        }
        written
    }

    /// Map to vJoy's button ([`VJoyWriter::hold_vjoy_button`]). The state lock is never held
    /// over the write.
    fn hold_button(&self, vjoy_id: u32, button: u32, source: u64, pressed: bool) -> bool {
        if !pressed {
            let let_go = lock(&self.state).holds.release(vjoy_id, button, source);
            if !let_go {
                return true;
            }
        }
        let written =
            self.send_vjoy(vjoy_id, VJoyWrite::Button(button, pressed)) == WriteOutcome::Written;
        if pressed {
            lock(&self.state)
                .holds
                .press(vjoy_id, button, source, written);
        }
        written
    }

    /// Why this vJoy device couldn't be opened, if the driver failed.
    fn open_failure(&self, vjoy_id: u32) -> Option<String> {
        let reason = lock(&self.state).open_failed.get(&vjoy_id).cloned()?;
        // Turned off since: missing, not failing. Held by another program since: in use.
        (!self.vjoy_turned_off(vjoy_id) && !self.vjoy.held_elsewhere(vjoy_id)).then_some(reason)
    }

    /// The driver runs and no longer lists this device (turned off in the vJoy configuration).
    fn vjoy_turned_off(&self, vjoy_id: u32) -> bool {
        self.vjoy.driver_found() && !self.vjoy.listed(vjoy_id)
    }

    /// The driver failure a read of this claimed output meets: its device couldn't be opened
    /// (a read never tries to). None for an output that is missing, not claimed or in use by
    /// another program: it reads neutral (06 S48).
    pub fn vjoy_failure(&self, vjoy_id: u32, input_type: InputType, id: u32) -> Option<String> {
        let reason = self.open_failure(vjoy_id)?;
        let kind = kind_of(input_type).filter(|k| *k != Kind::Key)?;
        self.vjoy_allows(vjoy_id, kind, id).then_some(reason)
    }

    /// The driver failure behind a write's outcome, if it is one.
    fn write_failure(&self, vjoy_id: u32, outcome: &WriteOutcome) -> Option<String> {
        let WriteOutcome::Failed(text) = outcome else {
            return None;
        };
        if !self.vjoy_held(vjoy_id) {
            return self.open_failure(vjoy_id);
        }
        // Turned off in the vJoy configuration, or taken by another program, while the Run
        // goes: missing or in use, not failing.
        (!self.vjoy_turned_off(vjoy_id) && !self.vjoy.held_elsewhere(vjoy_id)).then(|| text.clone())
    }

    /// The write, then its OUTPUT (or BLOCKED) trace line for a ticked current input.
    fn send_vjoy(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        let outcome = self.write_vjoy_inner(vjoy_id, write);
        self.trace_output(vjoy_id, write, &outcome);
        outcome
    }

    /// `trace.output(vjoy_id, kind, id, value, result)`.
    fn trace_output(&self, vjoy_id: u32, write: VJoyWrite, outcome: &WriteOutcome) {
        let (kind, index, value) = match write {
            VJoyWrite::Axis(n, v) => (trace::Kind::Axis, n, trace::Value::Axis(v)),
            VJoyWrite::Button(n, on) => (trace::Kind::Button, n, trace::Value::Button(on)),
            VJoyWrite::Hat(n, direction) => (
                trace::Kind::Hat,
                n,
                trace::Value::Text(format!("HatDirection.{direction:?}")),
            ),
        };
        let result = match outcome {
            WriteOutcome::Written => "written".to_owned(),
            WriteOutcome::NotRunning => "blocked (not running)".to_owned(),
            WriteOutcome::NotClaimed => {
                format!("blocked (not claimed by the vJoy {vjoy_id} module)")
            }
            WriteOutcome::Missing(text) => format!("missing ({text})"),
            WriteOutcome::Failed(text) => format!("failed: {text}"),
        };
        let name = output_trace_name(kind, index);
        self.tap.with(|tracer, labeler| {
            // Timing probes (01 S179): the first output write of the event (t5).
            tracer.timing_output();
            if !tracer.enabled() {
                return;
            }
            let w = trace::OutputWrite {
                vjoy_id,
                kind,
                index,
                value: &value,
                name: &name,
                result: &result,
            };
            tracer.output(&w, || match trace::current_input() {
                Some((device, kind, index)) => labeler(device, kind, index),
                None => String::new(),
            });
        });
    }

    /// `output._write_vjoy`.
    fn write_vjoy_inner(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        if !lock(&self.state).sending {
            log::debug!(target: "system", "Output not sent: no profile is running.");
            return WriteOutcome::NotRunning;
        }
        let (kind, id) = match write {
            VJoyWrite::Axis(n, _) => (Kind::Axis, n),
            VJoyWrite::Button(n, _) => (Kind::Button, n),
            VJoyWrite::Hat(n, _) => (Kind::Hat, n),
        };
        if !self.vjoy_allows(vjoy_id, kind, id) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy {vjoy_id} {} {id}", kind.name()),
                &format!(
                    "Output blocked: vJoy {vjoy_id} {} {id} is not claimed by its output \
                     module. Claim it on the vJoy {vjoy_id} output module to use it.",
                    kind.name()
                ),
            );
            return WriteOutcome::NotClaimed;
        }
        if !self.open_vjoy(vjoy_id) {
            if lock(&self.state).vjoy_off.contains(&vjoy_id) {
                return WriteOutcome::Missing(format!("vJoy {vjoy_id} is not available"));
            }
            return WriteOutcome::Failed(format!("vJoy {vjoy_id} not open"));
        }
        if !self.vjoy.has(vjoy_id, kind, id) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-missing {vjoy_id} {} {id}", kind.name()),
                &format!(
                    "Output blocked: vJoy {vjoy_id} has no {} {id}.",
                    kind.name()
                ),
            );
            return WriteOutcome::Missing(format!("vJoy {vjoy_id} has no {} {id}", kind.name()));
        }
        if let Err(error) = self.vjoy.write(vjoy_id, write) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-error {vjoy_id} {} {id}", kind.name()),
                &format!("vJoy write failed: {error}"),
            );
            return WriteOutcome::Failed(error);
        }
        let now = self.now();
        let mut state = lock(&self.state);
        state.last_active.insert(vjoy_id, now);
        state.taps.entry(vjoy_id).or_default().mark(write);
        self.note_write(&mut state);
        WriteOutcome::Written
    }

    /// `output._linear_axis_id`: the axis id at this place in the device's axis list (1 =
    /// the first axis); `None` when there is none or no axis of the device is claimed (the
    /// device then stays closed).
    pub fn linear_axis_id(&self, vjoy_id: u32, linear_index: u32) -> Option<u32> {
        if self.vjoy_claim(vjoy_id).axes.is_empty() || !self.open_vjoy(vjoy_id) {
            return None;
        }
        self.vjoy.axis_at(vjoy_id, linear_index)
    }

    /// `output.write_vjoy_axis_linear`: writes an axis given by its position in the axis
    /// list (1 = first axis). A device is opened only for a claimed axis (S49, S51).
    pub fn write_vjoy_axis_linear(&self, vjoy_id: u32, linear_index: u32, value: f64) -> bool {
        let Some(axis) = self.linear_axis_id(vjoy_id, linear_index) else {
            return false;
        };
        self.write_vjoy_outcome(vjoy_id, VJoyWrite::Axis(axis, value)) == WriteOutcome::Written
    }

    /// A claimed vJoy output's value now; neutral when unclaimed, missing or not held: a
    /// read never opens a device (`output.vjoy_value`, 06 Q16).
    pub fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        let neutral = match input_type {
            InputType::JoystickAxis => InputValue::Axis(0.0),
            InputType::JoystickHat => InputValue::Hat(HatDirection::Center),
            _ => InputValue::Button(false),
        };
        let Some(kind) = kind_of(input_type).filter(|k| *k != Kind::Key) else {
            return neutral;
        };
        if !self.vjoy_allows(vjoy_id, kind, id)
            || !self.vjoy_held(vjoy_id)
            || !self.vjoy.has(vjoy_id, kind, id)
        {
            return neutral;
        }
        self.vjoy.value(vjoy_id, kind, id).unwrap_or(neutral)
    }

    /// Another program holds this vJoy, so the program can't use it (`output.vjoy_in_use_elsewhere`).
    pub fn vjoy_in_use_elsewhere(&self, vjoy_id: u32) -> bool {
        self.vjoy.held_elsewhere(vjoy_id)
    }

    /// The values of the claimed controls of a vJoy the program holds: axes (-1..1) then
    /// buttons (1.0 pressed, else 0.0), each only when the device has it. Empty when the
    /// program doesn't hold the device: a viewer never opens one (`output.vjoy_state`, hats
    /// not asked for).
    pub fn vjoy_state(&self, vjoy_id: u32, claim: &Claim) -> Vec<(Kind, u32, f64)> {
        if !self.vjoy_held(vjoy_id) {
            return Vec::new();
        }
        let mut state = Vec::new();
        for &axis in &claim.axes {
            if self.vjoy.has(vjoy_id, Kind::Axis, axis) {
                // A value the driver doesn't give is the axis's rest (`getattr(axis, "_value", 0.0)`).
                let value = match self.vjoy.value(vjoy_id, Kind::Axis, axis) {
                    Some(InputValue::Axis(v)) => v,
                    _ => 0.0,
                };
                state.push((Kind::Axis, axis, value));
            }
        }
        for &button in &claim.buttons {
            if self.vjoy.has(vjoy_id, Kind::Button, button) {
                let pressed = matches!(
                    self.vjoy.value(vjoy_id, Kind::Button, button),
                    Some(InputValue::Button(true))
                );
                state.push((Kind::Button, button, if pressed { 1.0 } else { 0.0 }));
            }
        }
        state
    }

    /// Buttons and hats of a held vJoy pressed since the last call, cleared by it, so a
    /// press and release between two reads still shows (`output.vjoy_taps`, S153). A hat
    /// is reported as (Kind::Hat, hat number): any non-centre direction written marks it,
    /// the direction itself is not kept. Empty when the program doesn't hold the device.
    pub fn vjoy_taps(&self, vjoy_id: u32) -> Vec<(Kind, u32)> {
        let mut state = lock(&self.state);
        if !state.held.contains(&vjoy_id) {
            return Vec::new();
        }
        let Some(taps) = state.taps.remove(&vjoy_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for bit in 0..128u32 {
            if taps.buttons & (1u128 << bit) != 0 {
                out.push((Kind::Button, bit + 1));
            }
        }
        for bit in 0..32u32 {
            if taps.hats & (1u32 << bit) != 0 {
                out.push((Kind::Hat, bit + 1));
            }
        }
        out
    }

    /// Sends a value to an Xbox control (`output.write_xbox`): a pass-through to ViGEm, to
    /// the pads Xbox Setup turned on, only while a Run sends (06 Q19).
    pub fn write_xbox_value(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        if !lock(&self.state).sending {
            return false;
        }
        if !self.xbox_pads_on().contains(&pad_id) {
            let label = self.xbox_pad_label(pad_id);
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("xbox-off {pad_id}"),
                &format!("Not sent: {label} is off in Xbox Setup"),
            );
            return false;
        }
        let was_plugged = self.xbox.plugged().contains(&pad_id);
        let result = self.xbox.apply(pad_id, target, value);
        let mut state = lock(&self.state);
        match result {
            Ok(()) => {
                self.note_write(&mut state);
                true
            }
            Err(error) => {
                Self::log_once(
                    &mut state,
                    format!("xbox-error {pad_id}"),
                    &format!("Xbox pad {pad_id} write failed: {error}"),
                );
                drop(state);
                if !was_plugged && self.xbox.plugged().contains(&pad_id) {
                    // Plugged in, then the value failed: the plug counts (12 S42).
                    self.note_write(&mut lock(&self.state));
                }
                false
            }
        }
    }

    // ---- Keep-alive (06 S54, S189) ----

    /// Arms the device's check `delay` from now (`output._arm_keep_alive`): one timer per
    /// device, a Run timer (Stop cancels it). `after` is the check re-arming itself; `None`
    /// arms one at an open, only while the option is on and none is alive.
    fn arm_keep_alive(&self, vjoy_id: u32, after: Option<u64>, delay: Duration) {
        let (scope, token) = {
            let mut state = lock(&self.state);
            if after.is_none() && !state.keep_alive_on {
                return;
            }
            if !state.held.contains(&vjoy_id) {
                return;
            }
            let current = state.keep_alive.get(&vjoy_id);
            match after {
                None if current.is_some_and(|(_, t)| t.is_alive()) => return,
                Some(token) if current.is_none_or(|(t, _)| *t != token) => return,
                _ => {}
            }
            let Some(scope) = state.scope.clone() else {
                return;
            };
            state.next_token += 1;
            (scope, state.next_token)
        };
        let me = self.clone();
        let timer = scope.timer(
            &format!("vJoy {vjoy_id} keep-alive"),
            delay,
            AtStop::Cancel,
            move |_| me.keep_alive_check(vjoy_id, token),
        );
        lock(&self.state).keep_alive.insert(vjoy_id, (token, timer));
    }

    /// Resets a held vJoy with no write for [`KEEP_ALIVE`], then checks again that long
    /// after its last write (`output._keep_alive_check`). A released device arms nothing.
    fn keep_alive_check(&self, vjoy_id: u32, token: u64) {
        let idle = {
            let mut state = lock(&self.state);
            if !state.held.contains(&vjoy_id) {
                if state
                    .keep_alive
                    .get(&vjoy_id)
                    .is_some_and(|(t, _)| *t == token)
                {
                    state.keep_alive.remove(&vjoy_id);
                }
                return;
            }
            let last = state.last_active.get(&vjoy_id).copied().unwrap_or_default();
            self.now().saturating_sub(last)
        };
        let mut wait = KEEP_ALIVE;
        if idle >= KEEP_ALIVE {
            match self.vjoy.refresh(vjoy_id) {
                Ok(()) => {
                    let now = self.now();
                    let mut state = lock(&self.state);
                    state.last_active.insert(vjoy_id, now);
                    self.note_write(&mut state);
                    drop(state);
                    // The OUTPUT line, not tied to a ticked input (06 S54).
                    self.tap
                        .with(|tracer, _| tracer.vjoy_keep_alive(vjoy_id, idle.as_secs_f64()));
                }
                Err(error) => {
                    log::error!(target: "system", "vJoy {vjoy_id} keep-alive failed: {error}");
                }
            }
        } else {
            // Never less than a little: a clock going back can't spin it.
            wait = (KEEP_ALIVE - idle).max(Duration::from_secs(1));
        }
        self.arm_keep_alive(vjoy_id, Some(token), wait);
    }

    /// Keep-alive timers armed now, by vJoy number.
    pub fn keep_alive_armed(&self) -> Vec<u32> {
        lock(&self.state)
            .keep_alive
            .iter()
            .filter(|(_, (_, t))| t.is_alive())
            .map(|(id, _)| *id)
            .collect()
    }
}

// ---- The script vJoy object (`output.ScriptVJoy`) ------------------------------------------

/// The "vjoy" object user scripts get (`output.ScriptVJoy`): used like the old driver proxy
/// (`vjoy[1].button(3).is_pressed = True`) but every read and write goes through the output
/// module, so unclaimed outputs are blocked. The scripting crate wraps these calls:
/// `device(n)` for `vjoy[n]`, then `axis(..)` / `button(i)` / `hat(i)` and their getters
/// and setters. A read never opens a device; a write opens it only when claimed.
/// A read or write that meets a failing vJoy driver tells `failed` why.
#[derive(Clone)]
pub struct ScriptVJoy {
    output: OutputModule,
    failed: VJoyFailed,
}

/// Told the reason when a script meets a failing vJoy driver.
pub type VJoyFailed = Arc<dyn Fn(String) + Send + Sync>;

/// One vJoy device as a script sees it: claimed outputs only (`output._ScriptDevice`).
#[derive(Clone)]
pub struct ScriptDevice {
    vjoy: ScriptVJoy,
    vjoy_id: u32,
}

/// A script's axis (`output._ScriptAxis`); `value` reads -1..1, `set_value` writes.
#[derive(Clone)]
pub struct ScriptAxis {
    vjoy: ScriptVJoy,
    vjoy_id: u32,
    axis_id: u32,
}

/// A script's button (`output._ScriptButton`).
#[derive(Clone)]
pub struct ScriptButton {
    vjoy: ScriptVJoy,
    vjoy_id: u32,
    button_id: u32,
}

/// A script's hat (`output._ScriptHat`).
#[derive(Clone)]
pub struct ScriptHat {
    vjoy: ScriptVJoy,
    vjoy_id: u32,
    hat_id: u32,
}

impl ScriptVJoy {
    pub fn new(output: OutputModule, failed: VJoyFailed) -> Self {
        Self { output, failed }
    }

    /// `vjoy[vjoy_id]`.
    pub fn device(&self, vjoy_id: u32) -> ScriptDevice {
        ScriptDevice {
            vjoy: self.clone(),
            vjoy_id,
        }
    }

    /// The axis at this place in the device's axis list ([`OutputModule::linear_axis_id`]).
    pub fn linear_axis_id(&self, vjoy_id: u32, linear_index: u32) -> Option<u32> {
        let axis = self.output.linear_axis_id(vjoy_id, linear_index);
        if axis.is_none() && !self.output.vjoy_claim(vjoy_id).axes.is_empty() {
            if let Some(reason) = self.output.open_failure(vjoy_id) {
                (self.failed)(reason);
            }
        }
        axis
    }

    fn read(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        if let Some(reason) = self.output.vjoy_failure(vjoy_id, input_type, id) {
            (self.failed)(reason);
        }
        self.output.vjoy_value(vjoy_id, input_type, id)
    }

    fn write(&self, vjoy_id: u32, write: VJoyWrite) {
        let outcome = self.output.write_vjoy_outcome(vjoy_id, write);
        if let Some(reason) = self.output.write_failure(vjoy_id, &outcome) {
            (self.failed)(reason);
        }
    }
}

impl ScriptDevice {
    pub fn vjoy_id(&self) -> u32 {
        self.vjoy_id
    }

    /// `device.axis(axis_id=, linear_index=)`: an axis by id, else by its place in the axis
    /// list (`_linear_axis_id`, which opens the device only for a claimed axis); none found
    /// is axis 0, which no claim has.
    pub fn axis(&self, axis_id: Option<u32>, linear_index: Option<u32>) -> ScriptAxis {
        let id = match (axis_id, linear_index) {
            (None, Some(index)) => self.vjoy.linear_axis_id(self.vjoy_id, index).unwrap_or(0),
            (id, _) => id.unwrap_or(0),
        };
        ScriptAxis {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            axis_id: id,
        }
    }

    pub fn button(&self, index: u32) -> ScriptButton {
        ScriptButton {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            button_id: index,
        }
    }

    pub fn hat(&self, index: u32) -> ScriptHat {
        ScriptHat {
            vjoy: self.vjoy.clone(),
            vjoy_id: self.vjoy_id,
            hat_id: index,
        }
    }
}

impl ScriptAxis {
    pub fn value(&self) -> f64 {
        match self
            .vjoy
            .read(self.vjoy_id, InputType::JoystickAxis, self.axis_id)
        {
            InputValue::Axis(v) => v,
            _ => 0.0,
        }
    }

    pub fn set_value(&self, value: f64) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Axis(self.axis_id, value));
    }
}

impl ScriptButton {
    pub fn is_pressed(&self) -> bool {
        matches!(
            self.vjoy
                .read(self.vjoy_id, InputType::JoystickButton, self.button_id),
            InputValue::Button(true)
        )
    }

    pub fn set_pressed(&self, pressed: bool) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Button(self.button_id, pressed));
    }
}

impl ScriptHat {
    pub fn direction(&self) -> HatDirection {
        match self
            .vjoy
            .read(self.vjoy_id, InputType::JoystickHat, self.hat_id)
        {
            InputValue::Hat(d) => d,
            _ => HatDirection::Center,
        }
    }

    pub fn set_direction(&self, direction: HatDirection) {
        self.vjoy
            .write(self.vjoy_id, VJoyWrite::Hat(self.hat_id, direction));
    }
}

/// The output's name in the OUTPUT line (`trace.output`): "axis X", "axis Slider 1",
/// "Button 3", "Hat 1"; an axis the program has no name for reads "axis Axis 9".
fn output_trace_name(kind: trace::Kind, index: u32) -> String {
    if kind != trace::Kind::Axis {
        return trace::output_name(kind, index);
    }
    let long = match index {
        1 => "X Axis".to_owned(),
        2 => "Y Axis".to_owned(),
        3 => "Z Axis".to_owned(),
        4 => "X Rotation".to_owned(),
        5 => "Y Rotation".to_owned(),
        6 => "Z Rotation".to_owned(),
        7 => "Slider 1".to_owned(),
        8 => "Slider 2".to_owned(),
        n => format!("Axis {n}"),
    };
    let short = long.strip_suffix(" Axis").unwrap_or(&long);
    format!("axis {}", short.trim())
}

impl VJoyWriter for OutputModule {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.write_vjoy_outcome(vjoy_id, write) == WriteOutcome::Written
    }

    fn hold_vjoy_button(&mut self, vjoy_id: u32, button: u32, source: u64, pressed: bool) -> bool {
        self.hold_button(vjoy_id, button, source, pressed)
    }

    fn hold_vjoy_value(
        &mut self,
        vjoy_id: u32,
        hold: VJoyHold,
        source: u64,
        pressed: bool,
    ) -> bool {
        self.hold_value(vjoy_id, hold, source, pressed)
    }

    fn forget_vjoy_holds(&mut self) {
        let mut state = lock(&self.state);
        state.holds.clear();
        state.values.clear();
    }
}

impl XboxWriter for OutputModule {
    fn write_xbox(&mut self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        self.write_xbox_value(pad_id, target, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::VirtualClock;
    use crate::run_scope::{HostTimer, TimerHost};
    use serde_json::json;
    use std::time::SystemTime;

    const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

    fn doc(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    fn write_module(folder: &Path, name: &str, module: Value, id: Option<&str>) {
        let dir = folder.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
        if let Some(id) = id {
            fs::write(
                dir.join(ID_FILE),
                json!({"format": 1, "id": id, "name": name}).to_string(),
            )
            .unwrap();
        }
    }

    fn temp_folder(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin-modules-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn stick() -> ConnectedDevice {
        ConnectedDevice {
            guid: STICK.to_owned(),
            name: "Test Stick".to_owned(),
        }
    }

    // test_module_claim.py::test_read_claim_gives_clean_ids
    #[test]
    fn read_claim_gives_clean_ids() {
        let claim = Claim::read(&doc(json!({"claim": {
            "buttons": [3, "1", 3, -2, "x", 0],
            "axes": [2.0, 1],
            "hats": [],
            "keys": [30, 30, 65566],
            "friendly": {"button:3": " Fire "}
        }})));
        assert_eq!(claim.buttons, BTreeSet::from([1, 3]));
        assert_eq!(claim.axes, BTreeSet::from([1, 2]));
        assert_eq!(claim.keys, vec![30, 30, 65566]);
        assert_eq!(claim.friendly(Kind::Button, 3), "Fire");
        assert_eq!(claim.friendly(Kind::Button, 4), "");
    }

    // test_module_claim.py::test_missing_claim_reads_as_empty, test_keys_alone_are_not_empty
    #[test]
    fn missing_claim_reads_as_empty_and_keys_count() {
        assert!(Claim::read(&doc(json!({}))).is_empty());
        assert!(Claim::read(&doc(json!({"claim": "bad"}))).is_empty());
        assert!(!Claim::read(&doc(json!({"claim": {"keys": [30]}}))).is_empty());
    }

    // test_module_claim.py::test_allows_and_ids_by_kind, test_kind_of_input_types_and_names
    #[test]
    fn allows_and_kinds() {
        let claim = Claim::read(&doc(
            json!({"claim": {"buttons": [1], "axes": [2], "hats": [3]}}),
        ));
        assert!(claim.allows(Kind::Button, 1));
        assert!(!claim.allows(Kind::Button, 2));
        assert!(claim.allows(Kind::Axis, 2));
        assert!(claim.allows(Kind::Hat, 3));
        assert_eq!(claim.ids(Kind::Axis), BTreeSet::from([2]));
        assert_eq!(kind_of(InputType::JoystickHat), Some(Kind::Hat));
        assert_eq!(kind_of(InputType::Keyboard), Some(Kind::Key));
        assert_eq!(kind_of(InputType::Mouse), None);
    }

    // test_keyboard_gate.py (key id, claimed / unclaimed, no saved claim, bare scan codes)
    #[test]
    fn keyboard_claims() {
        assert_eq!(key_id(0x1D, true), 0x1001D);
        let claim = Claim::read(&doc(json!({"claim": {"keys": [key_id(30, false)]}})));
        assert!(claim_allows_key(Some(&claim), 30, false));
        assert!(!claim_allows_key(Some(&claim), 31, false));
        let none = Claim::read(&doc(json!({"claim": {"keys": []}})));
        assert!(claim_allows_key(Some(&none), 31, false));
        let chosen = Claim::read(&doc(json!({"claim": {"keys": [], "keysChosen": true}})));
        assert!(!claim_allows_key(Some(&chosen), 31, false));
        let bare = Claim::read(&doc(json!({"claim": {"keys": [30]}})));
        assert!(claim_allows_key(Some(&bare), 30, true));
    }

    fn entry(name: &str, id: &str) -> FolderEntry {
        FolderEntry {
            path: PathBuf::from(name),
            name: name.to_owned(),
            id: id.to_owned(),
            shown: String::new(),
        }
    }

    /// Fails on the old code: `numbered_folder_name` did not exist, so a stick whose folder is
    /// "Pilot (2)" because another device has "Pilot" kept the plain name (02 S13).
    #[test]
    fn a_numbered_folder_names_its_stick_only_when_another_device_has_the_plain_name() {
        let one = "7E570001-0001-7E57-7E57-000000000001";
        let two = "7E570002-0002-7E57-7E57-000000000002";
        let both = [entry("Pilot", one), entry("Pilot (2)", two)];
        assert_eq!(
            numbered_folder_name(&both, two, "Pilot").as_deref(),
            Some("Pilot (2)")
        );
        // The first stick, and a stick with no folder, keep their names.
        assert_eq!(numbered_folder_name(&both, one, "Pilot"), None);
        assert_eq!(
            numbered_folder_name(&both, "7E57FFFF-0000-0000-0000-000000000000", "Pilot"),
            None
        );
        // Alone (02 S15): nothing else has the plain name, so the stick is not renamed here
        // (its stored twin name stays, 02 S16).
        assert_eq!(numbered_folder_name(&both[1..], two, "Pilot"), None);
        // A driver name that itself ends in "(2)", and an alias: not numbered again.
        let own = [entry("Gadget", one), entry("Gadget (2)", two)];
        assert_eq!(numbered_folder_name(&own, two, "Gadget (2)"), None);
        assert_eq!(numbered_folder_name(&both, two, "Throttle"), None);
        // Two folders already numbered keep their numbers.
        let three = [entry("Pilot", one), entry("Pilot (3)", two)];
        assert_eq!(
            numbered_folder_name(&three, two, "Pilot").as_deref(),
            Some("Pilot (3)")
        );
    }

    #[test]
    fn guid_keys_compare_any_spelling() {
        assert_eq!(
            guid_key("{7E570001-0001-7E57-7E57-000000000001}"),
            guid_key(STICK)
        );
        assert_eq!(stored_guid_key(STICK), "7E57000100017E577E57000000000001");
    }

    #[test]
    fn names_and_directions() {
        assert!(is_gremlin_xbox_name("Xbox 360 Controller"));
        assert!(is_gremlin_xbox_name("Xbox 360 2"));
        assert!(is_gremlin_xbox_name("xbox"));
        assert!(!is_gremlin_xbox_name("Xbox Wireless Controller"));
        assert!(is_output_name("vJoy 1"));
        assert_eq!(xbox_pad_of("Xbox 360 Controller"), 1);
        assert_eq!(xbox_pad_of("Xbox 360 3"), 3);
        assert_eq!(xbox_pad_of("Xbox pad 9"), 1);
        assert_eq!(vjoy_id_from_name("vJoy 1 (2)"), 1);
        assert_eq!(
            module_direction(&doc(json!({"direction": "Target"})), "x", "x"),
            Direction::Dest
        );
        assert_eq!(
            module_direction(&doc(json!({"device": "vJoy 2"})), "x", "x"),
            Direction::Dest
        );
        assert_eq!(
            module_direction(&doc(json!({})), "test_stick", "Test Stick"),
            Direction::Source
        );
    }

    // util.with_center_calibration / no_center_calibration; calibration.curve_problem
    #[test]
    fn curves_calibrate_as_python_does() {
        assert_eq!(default_calibration(0), 0.0);
        assert_eq!(default_calibration(32767), 1.0);
        assert_eq!(default_calibration(-32768), -1.0);
        assert_eq!(default_calibration(99_999), 1.0);
        let centre = Curve {
            low: -1000,
            center_low: -100,
            center_high: 100,
            high: 1000,
            with_center: true,
        };
        assert_eq!(centre.apply(50), 0.0);
        assert_eq!(centre.apply(-550), -0.5);
        assert_eq!(centre.apply(550), 0.5);
        let slider = Curve {
            low: 0,
            center_low: 0,
            center_high: 0,
            high: 1000,
            with_center: false,
        };
        assert_eq!(slider.apply(250), -0.5);
        assert_eq!(slider.apply(-5), -1.0);
        assert_eq!(
            Curve::from_value(&json!([10, 0, 0, 5, true])),
            None,
            "low not below high"
        );
        assert_eq!(Curve::from_value(&json!([0, 50, 10, 100, 1])), None);
        assert_eq!(
            Curve::from_value(&json!([0, 50, 10, 100, false])).map(|c| c.with_center),
            Some(false)
        );
        assert_eq!(Curve::from_value(&json!([0, 1, 2])), None);
    }

    // test_input_module_gate.py: claimed axis passes, unclaimed button dropped, dest vJoy
    // never enters, OSC passes, unknown device dropped; test_logical_events_pass_gate.py.
    #[test]
    fn the_gate_passes_only_what_input_modules_claim() {
        let folder = temp_folder("gate");
        write_module(
            &folder,
            "Test Stick",
            json!({"device": "Test Stick", "direction": "source",
                   "boundGuidLocal": stored_guid_key(STICK),
                   "claim": {"buttons": [1], "axes": [1]}}),
            Some(&stored_guid_key(STICK)),
        );
        write_module(
            &folder,
            "vJoy 1",
            json!({"device": "vJoy 1", "direction": "dest",
                   "boundGuidLocal": "7E570101-0101-7E57-7E57-010000000001",
                   "claim": {"buttons": [1]}}),
            Some("name:vjoy_1"),
        );
        write_module(&folder, "cache", json!({"device": "Nope"}), None);
        let modules = read_modules(&folder);
        assert_eq!(modules.len(), 2);
        let sources = GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        };
        let gate = InputGate::build(&modules, &sources);
        let b = |n| InputId::Index(n);
        assert!(gate.allows(STICK, InputType::JoystickAxis, &b(1)));
        assert!(gate.allows(STICK, InputType::JoystickButton, &b(1)));
        assert!(!gate.allows(STICK, InputType::JoystickButton, &b(2)));
        assert!(!gate.allows(STICK, InputType::JoystickHat, &b(1)));
        let vjoy = "7e570101-0101-7e57-7e57-010000000001";
        assert!(!gate.allows(vjoy, InputType::JoystickButton, &b(1)));
        assert!(gate.allows(UUID_OSC, InputType::JoystickButton, &b(9)));
        assert!(gate.allows(UUID_LOGICAL_DEVICE, InputType::JoystickAxis, &b(4)));
        assert!(!gate.allows(
            "12345678-0000-0000-0000-000000000000",
            InputType::JoystickButton,
            &b(1)
        ));
        assert!(!gate.allows("", InputType::JoystickButton, &b(1)));
        // A vJoy read back as an input passes unfiltered.
        let read_back = InputGate::build(
            &modules,
            &GateSources {
                sticks: vec![stick()],
                vjoys: vec![(1, vjoy.to_owned())],
                vjoy_as_input: BTreeSet::from([1]),
                ..GateSources::default()
            },
        );
        assert!(read_back.allows(vjoy, InputType::JoystickButton, &b(7)));
        let _ = fs::remove_dir_all(&folder);
    }

    // runtime._bind_live_physical: a connected stick found by its folder's name when its id
    // is new; none found, nothing passes.
    #[test]
    fn a_stick_with_a_new_id_finds_its_folder_by_name() {
        let folder = temp_folder("by-name");
        write_module(
            &folder,
            "Test Stick",
            json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
            None,
        );
        let modules = read_modules(&folder);
        let gate = InputGate::build(
            &modules,
            &GateSources {
                sticks: vec![stick()],
                ..GateSources::default()
            },
        );
        assert!(gate.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
        let other = InputGate::build(
            &modules,
            &GateSources {
                sticks: vec![ConnectedDevice {
                    guid: STICK.into(),
                    name: "Other".into(),
                }],
                ..GateSources::default()
            },
        );
        assert!(!other.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
        let _ = fs::remove_dir_all(&folder);
    }

    // calibration.values_for_device: the module file wins, else the fallback, else default;
    // Keyboard / OSC files are not calibrated.
    #[test]
    fn calibration_comes_from_the_sticks_input_module() {
        let folder = temp_folder("calibration");
        write_module(
            &folder,
            "Test Stick",
            json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
                   "calibration": {"1": [-1000, -100, 100, 1000, true], "2": [5, 0, 0, 1, true]}}),
            Some(&stored_guid_key(STICK)),
        );
        let modules = read_modules(&folder);
        let fallback: CalibrationFallback = Arc::new(|_, axis| {
            (axis == 3).then_some(Curve {
                low: 0,
                center_low: 0,
                center_high: 0,
                high: 100,
                with_center: false,
            })
        });
        let curves = Calibrations::build(&modules, &[stick()], Some(fallback));
        assert_eq!(curves.apply(STICK, 1, 550), 0.5);
        // A bad curve in the file is dropped: the default.
        assert_eq!(curves.apply(STICK, 2, 32767), 1.0);
        assert_eq!(curves.apply(STICK, 3, 75), 0.5);
        assert_eq!(curves.apply(STICK, 4, -32768), -1.0);
        let inputs = InputModules::new();
        inputs.reload(
            &folder,
            &GateSources {
                sticks: vec![stick()],
                ..GateSources::default()
            },
            None,
        );
        assert_eq!(inputs.calibrate(STICK, 1, -550), -0.5);
        let _ = fs::remove_dir_all(&folder);
    }

    // ---- Output module ----

    #[derive(Default)]
    struct FakeDevices {
        held: Mutex<BTreeSet<u32>>,
        busy: Mutex<BTreeSet<u32>>,
        writes: Mutex<Vec<(u32, VJoyWrite)>>,
        refreshed: Mutex<Vec<u32>>,
        acquired: Mutex<u32>,
        /// Turned off in the vJoy configuration tool: the device list still has them.
        driver_off: Mutex<BTreeSet<u32>>,
        taken: Mutex<BTreeSet<u32>>,
        /// The driver fails: opening and writing give this error.
        failing: Mutex<Option<String>>,
    }

    impl VJoyDevices for FakeDevices {
        fn owned(&self, vjoy_id: u32) -> bool {
            !lock(&self.taken).contains(&vjoy_id)
        }
        fn listed(&self, vjoy_id: u32) -> bool {
            vjoy_id <= 2 && !lock(&self.driver_off).contains(&vjoy_id)
        }
        fn in_device_list(&self, vjoy_id: u32) -> bool {
            vjoy_id <= 2
        }
        /// Axes 1, 2 and 6 (sparse).
        fn axis_at(&self, _: u32, linear_index: u32) -> Option<u32> {
            [1, 2, 6]
                .get(usize::try_from(linear_index).ok()?.checked_sub(1)?)
                .copied()
        }
        fn vjoy_of_guid(&self, _: &str) -> Option<u32> {
            None
        }
        fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError> {
            if lock(&self.busy).contains(&vjoy_id) {
                return Err(OpenError::Busy("busy".into()));
            }
            let failing = lock(&self.failing).clone();
            if let Some(text) = failing {
                return Err(OpenError::Failed(text));
            }
            *lock(&self.acquired) += 1;
            lock(&self.held).insert(vjoy_id);
            Ok(())
        }
        fn relinquish(&self, vjoy_id: u32) {
            lock(&self.held).remove(&vjoy_id);
        }
        fn has(&self, _: u32, kind: Kind, id: u32) -> bool {
            kind != Kind::Hat || id <= 2
        }
        fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String> {
            let failing = lock(&self.failing).clone();
            if let Some(text) = failing {
                return Err(text);
            }
            lock(&self.writes).push((vjoy_id, write));
            Ok(())
        }
        fn value(&self, vjoy_id: u32, _: Kind, id: u32) -> Option<InputValue> {
            lock(&self.writes).iter().rev().find_map(|(v, w)| match w {
                VJoyWrite::Button(n, p) if *v == vjoy_id && *n == id => {
                    Some(InputValue::Button(*p))
                }
                _ => None,
            })
        }
        fn held_elsewhere(&self, vjoy_id: u32) -> bool {
            lock(&self.busy).contains(&vjoy_id) && !lock(&self.held).contains(&vjoy_id)
        }
        fn refresh(&self, vjoy_id: u32) -> Result<(), String> {
            lock(&self.refreshed).push(vjoy_id);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakePads {
        sent: Mutex<Vec<(u32, XboxTarget)>>,
        plugged: Mutex<BTreeSet<u32>>,
        /// The index the bus answers for a plugged pad (`None`: the n-th plugged pad's n).
        index: Mutex<Option<u32>>,
    }

    impl XboxPads for FakePads {
        fn apply(&self, pad_id: u32, target: XboxTarget, _: XboxValue) -> Result<(), String> {
            lock(&self.plugged).insert(pad_id);
            lock(&self.sent).push((pad_id, target));
            Ok(())
        }
        fn plugged(&self) -> Vec<u32> {
            lock(&self.plugged).iter().copied().collect()
        }
        fn user_index(&self, pad_id: u32) -> Option<u32> {
            let plugged = lock(&self.plugged);
            let at = plugged.iter().position(|&p| p == pad_id)?;
            Some((*lock(&self.index)).unwrap_or(at as u32))
        }
        fn remove_all(&self) {
            lock(&self.plugged).clear();
        }
    }

    /// Run timers that only remember their delays (the keep-alive's checks are called by
    /// hand).
    #[derive(Default)]
    struct Host {
        delays: Mutex<Vec<Duration>>,
        clock: Option<Arc<dyn Clock>>,
    }

    struct NoTimer;
    impl HostTimer for NoTimer {
        fn cancel(&self) {}
    }

    impl TimerHost for Host {
        fn schedule(
            &self,
            _: &str,
            delay: Duration,
            _: Box<dyn FnOnce() + Send>,
        ) -> Box<dyn HostTimer> {
            lock(&self.delays).push(delay);
            Box::new(NoTimer)
        }
        fn clock(&self) -> Arc<dyn Clock> {
            self.clock.clone().unwrap()
        }
    }

    struct Rig {
        module: OutputModule,
        devices: Arc<FakeDevices>,
        pads: Arc<FakePads>,
        clock: VirtualClock,
        host: Arc<Host>,
        scope: RunScope,
        folder: PathBuf,
    }

    fn rig(tag: &str) -> Rig {
        let folder = temp_folder(tag);
        write_module(
            &folder,
            "vJoy 1",
            json!({"device": "vJoy 1", "direction": "dest",
                   "claim": {"buttons": [1, 2], "axes": [1], "hats": [1, 5]}}),
            Some("name:vjoy_1"),
        );
        write_module(
            &folder,
            "vJoy 2",
            json!({"device": "vJoy 2", "direction": "dest", "claim": {}}),
            Some("name:vjoy_2"),
        );
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(1000));
        let devices = Arc::new(FakeDevices::default());
        let pads = Arc::new(FakePads::default());
        let module = OutputModule::new(
            devices.clone(),
            pads.clone(),
            Arc::new(clock.clone()),
            &folder,
        );
        let host = Arc::new(Host {
            delays: Mutex::default(),
            clock: Some(Arc::new(clock.clone())),
        });
        let scope = RunScope::new();
        scope.set_host(host.clone());
        Rig {
            module,
            devices,
            pads,
            clock,
            host,
            scope,
            folder,
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    // test_output_guards.py: a vJoy write after Stop sends nothing; during a Run it is
    // sent; an Xbox write after Stop plugs no pad, during a Run reaches it.
    #[test]
    fn nothing_is_sent_while_stopped() {
        let mut r = rig("stopped");
        assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        assert!(!r
            .module
            .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        assert!(lock(&r.devices.writes).is_empty());
        assert!(r.pads.plugged().is_empty());
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        assert!(r
            .module
            .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        assert_eq!(lock(&r.devices.writes).len(), 1);
        assert_eq!(r.pads.plugged(), vec![1]);
        r.module.run_stopped();
        assert!(!r.module.vjoy_held(1));
        assert!(lock(&r.devices.held).is_empty());
        assert!(r.pads.plugged().is_empty());
        assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    }

    // G6 (03 S41): Home's card says "vJoy in use by another program" from the driver's answer
    // and only for a device the program does not hold itself. Fails on old code: the world
    // answered false for every id (`vjoy_in_use_elsewhere` had no owner here).
    #[test]
    fn a_vjoy_another_program_holds_is_told_by_the_output_module() {
        let r = rig("elsewhere");
        assert!(!r.module.vjoy_in_use_elsewhere(1));
        lock(&r.devices.busy).insert(1);
        assert!(r.module.vjoy_in_use_elsewhere(1));
        assert!(!r.module.vjoy_in_use_elsewhere(2));
    }

    // G6: the claimed controls of a held vJoy, axes then buttons, as `output.vjoy_state`
    // reads them; nothing for a device the program does not hold. Fails on old code: the
    // world's `vjoy_state` answered null for every device.
    #[test]
    fn the_claimed_values_of_a_held_vjoy_are_read_axes_then_buttons() {
        let mut r = rig("state");
        let claim = Claim {
            buttons: [1, 2].into(),
            axes: [1].into(),
            ..Claim::default()
        };
        assert!(r.module.vjoy_state(1, &claim).is_empty());
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
        assert_eq!(
            r.module.vjoy_state(1, &claim),
            vec![
                (Kind::Axis, 1, 0.0),
                (Kind::Button, 1, 0.0),
                (Kind::Button, 2, 1.0)
            ]
        );
        r.module.run_stopped();
        assert!(r.module.vjoy_state(1, &claim).is_empty());
    }

    // S153: a press and release between two reads is reported once, then cleared; a hat is
    // reported by number; nothing for a vJoy not held. Fails on old code: `vjoy_taps` did
    // not exist (and nothing marked presses), so the viewer saw only the value at the poll.
    #[test]
    fn a_quick_tap_between_two_reads_is_reported_once_then_cleared() {
        let mut r = rig("taps");
        assert!(r.module.vjoy_taps(1).is_empty());
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, false)));
        assert_eq!(r.module.vjoy_taps(1), vec![(Kind::Button, 2)]);
        assert!(r.module.vjoy_taps(1).is_empty());
        // A release alone marks nothing.
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, false)));
        assert!(r.module.vjoy_taps(1).is_empty());
    }

    #[test]
    fn a_hat_tap_is_reported_by_hat_number_and_a_vjoy_not_held_has_none() {
        let mut r = rig("taps_hat");
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        r.module
            .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
        r.module
            .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::Center));
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        assert_eq!(
            r.module.vjoy_taps(1),
            vec![(Kind::Button, 1), (Kind::Hat, 1)]
        );
        assert!(r.module.vjoy_taps(2).is_empty());
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        r.module.run_stopped();
        assert!(r.module.vjoy_taps(1).is_empty());
    }

    // G6: `gate.dest_last_change`: a button that went on first, then an axis that moved more
    // than 0.04; nothing while either state is empty (the first poll). Fails on old code: the
    // world answered None always, so a card's last line never named an output change.
    #[test]
    fn the_last_change_of_an_output_is_the_first_button_on_else_the_first_axis_moved() {
        let before = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 0.0)];
        assert_eq!(dest_last_change(&[], &before), None);
        assert_eq!(dest_last_change(&before, &[]), None);
        let both = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 1.0)];
        assert_eq!(dest_last_change(&before, &both), Some((Kind::Button, 1)));
        let axis = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 0.0)];
        assert_eq!(dest_last_change(&before, &axis), Some((Kind::Axis, 1)));
        // Within the 0.04 step, or a button already on: no change.
        let small = [(Kind::Axis, 1, 0.04), (Kind::Button, 1, 0.0)];
        assert_eq!(dest_last_change(&before, &small), None);
        let held = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 1.0)];
        assert_eq!(dest_last_change(&held, &held), None);
        // A button missing from the old state counts as off; an axis missing is skipped.
        assert_eq!(
            dest_last_change(
                &[(Kind::Axis, 1, 0.0)],
                &[(Kind::Axis, 1, 0.0), (Kind::Button, 3, 1.0)]
            ),
            Some((Kind::Button, 3))
        );
        assert_eq!(
            dest_last_change(&[(Kind::Button, 1, 0.0)], &[(Kind::Axis, 1, 0.9)]),
            None
        );
    }

    // output.xbox_slot (02 S105, S106): the bus's 0-based user index plus 1; nothing for a pad
    // that is not plugged in, and nothing for an index outside 0 to 3; asking never plugs.
    #[test]
    fn xbox_slot_is_the_bus_index_plus_one() {
        let mut r = rig("xbox-slot");
        assert_eq!(r.module.xbox_slot(1), None);
        assert!(r.pads.plugged().is_empty());
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        assert!(r
            .module
            .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        assert_eq!(r.module.xbox_slot(1), Some(1));
        assert_eq!(r.module.xbox_slot(2), None);
        *lock(&r.pads.index) = Some(3);
        assert_eq!(r.module.xbox_slot(1), Some(4));
        *lock(&r.pads.index) = Some(4);
        assert_eq!(r.module.xbox_slot(1), None);
        assert_eq!(r.pads.plugged(), vec![1]);
    }

    // output.reset_vjoy (the device list, when the vJoy devices changed): every held vJoy
    // is released; the Xbox pads stay plugged in.
    #[test]
    fn reset_vjoy_releases_vjoy_only() {
        let mut r = rig("reset-vjoy");
        assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
        assert!(r
            .module
            .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
        r.module.reset_vjoy();
        assert!(!r.module.vjoy_held(1));
        assert!(lock(&r.devices.held).is_empty());
        assert_eq!(r.pads.plugged(), vec![1]);
        assert!(r.module.keep_alive_armed().is_empty());
    }

    // output._passes / S106: unclaimed outputs are blocked; a device with no claim is not
    // opened at Run start; a control the device lacks is missing.
    #[test]
    fn only_claimed_outputs_are_written() {
        let r = rig("claims");
        r.module.run_started(r.scope.clone());
        assert!(!r.module.vjoy_held(2), "vJoy 2 claims nothing: not opened");
        assert_eq!(
            r.module.write_vjoy_outcome(1, VJoyWrite::Button(3, true)),
            WriteOutcome::NotClaimed
        );
        assert_eq!(
            r.module.write_vjoy_outcome(1, VJoyWrite::Axis(1, 0.5)),
            WriteOutcome::Written
        );
        assert!(matches!(
            r.module
                .write_vjoy_outcome(1, VJoyWrite::Hat(5, HatDirection::North)),
            WriteOutcome::Missing(_)
        ));
        assert!(matches!(
            r.module.write_vjoy_outcome(3, VJoyWrite::Button(1, true)),
            WriteOutcome::NotClaimed
        ));
        assert_eq!(r.module.vjoy_module_name(1), "vJoy 1");
    }

    // output.vjoy_value: neutral when unclaimed or not held; a read never opens a device.
    #[test]
    fn reads_never_open_a_device() {
        let mut r = rig("reads");
        assert_eq!(
            r.module.vjoy_value(1, InputType::JoystickButton, 1),
            InputValue::Button(false)
        );
        assert_eq!(*lock(&r.devices.acquired), 0);
        r.module.run_started(r.scope.clone());
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        assert_eq!(
            r.module.vjoy_value(1, InputType::JoystickButton, 1),
            InputValue::Button(true)
        );
        assert_eq!(
            r.module.vjoy_value(1, InputType::JoystickAxis, 4),
            InputValue::Axis(0.0)
        );
    }

    // output.vjoy_lost: only a device the program opened and no longer owns; one not
    // opened yet is not lost (05 S83).
    #[test]
    fn a_vjoy_is_lost_only_after_it_was_opened_and_taken() {
        let mut r = rig("lost");
        lock(&r.devices.taken).insert(1);
        assert!(!r.module.vjoy_lost(1));
        r.module.run_started(r.scope.clone());
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        assert!(r.module.vjoy_lost(1));
        lock(&r.devices.taken).clear();
        assert!(!r.module.vjoy_lost(1));
    }

    // output._open_vjoy: a busy device is retried every 3 s, not on every write.
    #[test]
    fn a_busy_vjoy_is_tried_again_after_a_few_seconds() {
        let mut r = rig("busy");
        lock(&r.devices.busy).insert(1);
        assert!(r.module.run_started(r.scope.clone()).is_empty());
        assert!(r.module.vjoy_busy_told(1));
        lock(&r.devices.busy).clear();
        assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        r.clock.step(Duration::from_secs(3));
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    }

    // test_xbox_pads.py::test_only_pads_that_are_on_are_sent_to
    #[test]
    fn only_pads_that_are_on_are_sent_to() {
        let mut r = rig("pads");
        r.module.run_started(r.scope.clone());
        assert_eq!(r.module.xbox_pads_on(), vec![1]);
        assert!(!r
            .module
            .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
        write_module(
            &r.folder,
            "Xbox 360 2",
            json!({"device": "Xbox 360 2", "direction": "dest"}),
            None,
        );
        r.module.refresh();
        assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
        assert!(r
            .module
            .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
    }

    // output.xbox_pad_label (the "Not sent: <pad> is off in Xbox Setup" line names the pad
    // so): the pad's Xbox output module's name, else its name to be.
    #[test]
    fn a_pad_is_named_by_its_module_else_by_its_name_to_be() {
        let r = rig("pad-label");
        assert_eq!(r.module.xbox_pad_label(1), "Xbox 360 Controller");
        assert_eq!(r.module.xbox_pad_label(3), "Xbox 360 3");
        write_module(
            &r.folder,
            "Xbox Pad 2",
            json!({"device": "Xbox Pad 2", "direction": "dest"}),
            None,
        );
        r.module.refresh();
        assert_eq!(r.module.xbox_pad_label(2), "Xbox Pad 2");
        assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
    }

    // test_vjoy_keep_alive_option.py: off arms nothing and never resets; on, an idle held
    // vJoy is reset after 60 s; the option applies at the next Run.
    #[test]
    fn the_keep_alive_follows_the_option() {
        let r = rig("keep-off");
        r.module.run_started(r.scope.clone());
        assert!(r.module.keep_alive_armed().is_empty());
        assert!(lock(&r.host.delays).is_empty());
        r.module.set_keep_alive(true);
        assert!(
            r.module.keep_alive_armed().is_empty(),
            "applies at the next Run"
        );
        r.module.run_stopped();
        r.scope.stop();
        r.scope.begin();
        r.module.run_started(r.scope.clone());
        assert_eq!(r.module.keep_alive_armed(), vec![1]);
        assert_eq!(*lock(&r.host.delays), vec![KEEP_ALIVE]);
    }

    #[test]
    fn an_idle_held_vjoy_is_reset_after_60_s() {
        let mut r = rig("keep-on");
        r.module.set_keep_alive(true);
        r.module.run_started(r.scope.clone());
        let token = lock(&r.module.state).keep_alive[&1].0;
        // Written 20 s in: the check at 60 s waits until 60 s after that write.
        r.clock.step(Duration::from_secs(20));
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        r.clock.step(Duration::from_secs(40));
        r.module.keep_alive_check(1, token);
        assert!(lock(&r.devices.refreshed).is_empty());
        assert_eq!(lock(&r.host.delays)[1], Duration::from_secs(20));
        let token = lock(&r.module.state).keep_alive[&1].0;
        r.clock.step(Duration::from_secs(20));
        r.module.keep_alive_check(1, token);
        assert_eq!(*lock(&r.devices.refreshed), vec![1]);
        assert_eq!(lock(&r.host.delays)[2], KEEP_ALIVE);
        assert_eq!(r.module.last_write_age(), Some(Duration::ZERO));
        // Released: the check arms nothing more.
        let token = lock(&r.module.state).keep_alive[&1].0;
        r.module.run_stopped();
        r.module.keep_alive_check(1, token);
        assert_eq!(lock(&r.host.delays).len(), 3);
        assert!(r.module.keep_alive_armed().is_empty());
    }

    // ---- Device folder lookup (store.device_dir) ----

    const OTHER: &str = "11111111-a8f5-11f1-8003-444553540000";

    fn put_folder(base: &Path, folder: &str, id: &str, shown: &str, module: Option<Value>) {
        let dir = base.join(folder);
        fs::create_dir_all(&dir).unwrap();
        if !id.is_empty() {
            fs::write(
                dir.join(ID_FILE),
                json!({"format": 1, "id": id, "name": shown}).to_string(),
            )
            .unwrap();
        }
        if let Some(module) = module {
            fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
        }
    }

    fn dir_name(found: DeviceDir<'_>) -> String {
        match found {
            DeviceDir::Existing(f) => f.name.clone(),
            DeviceDir::New(name) => format!("(new) {name}"),
        }
    }

    fn connected(name: &str, guid: &str) -> ConnectedDevice {
        ConnectedDevice {
            guid: guid.to_owned(),
            name: name.to_owned(),
        }
    }

    /// Stores a stick's real numbers in a folder's id file, as the program does.
    fn store_controls(base: &Path, folder: &str, id: &str, shown: &str, counts: (u64, u64, u64)) {
        fs::write(
            base.join(folder).join(ID_FILE),
            json!({"format": 1, "id": id, "name": shown,
                   "controls": {"buttons": counts.0, "axes": counts.1, "hats": counts.2}})
            .to_string(),
        )
        .unwrap();
    }

    fn dir_for(base: &Path, ctx: &DeviceContext, name: &str, guid: &str) -> String {
        dir_name(find_device_dir(&read_folders(base), ctx, name, guid))
    }

    /// 03 S151: the controls of a stick that isn't plugged in, from its folder. The stored axis
    /// ids win; without them the list is whole only when no other axes are possible; with no
    /// numbers at all it is what the module file ticks and names, never more.
    #[test]
    fn an_unplugged_sticks_controls_come_from_its_folder() {
        let base = temp_folder("known");
        let a = stored_guid_key(STICK);
        let doc = json!({"device": "Stick", "claim": {"buttons": [1, 4], "axes": [1, 7],
                         "hats": [], "friendly": {"button:9": "Eject"}}});
        put_folder(&base, "Stick", &a, "Stick", Some(doc));
        let folder = base.join("Stick");
        let only = known_controls(&folder);
        assert_eq!(
            (only.axes, only.buttons, only.hats, only.complete),
            (vec![1, 7], vec![1, 4, 9], vec![], false)
        );
        // Three axes, two ticked: which the third is isn't known.
        store_controls(&base, "Stick", &a, "Stick", (12, 3, 1));
        let part = known_controls(&folder);
        assert_eq!((part.axes, part.complete), (vec![1, 7], false));
        assert_eq!((part.buttons.len(), part.hats), (12, vec![1]));
        // As many as are ticked, or all eight: no doubt.
        store_controls(&base, "Stick", &a, "Stick", (12, 2, 1));
        assert_eq!(
            known_controls(&folder),
            KnownControls::full(vec![1, 7], 12, 1)
        );
        store_controls(&base, "Stick", &a, "Stick", (12, 8, 1));
        assert_eq!(
            known_controls(&folder),
            KnownControls::full((1..=8).collect(), 12, 1)
        );
        // Stored ids.
        fs::write(
            folder.join(ID_FILE),
            json!({"format": 1, "id": a, "name": "Stick", "controls":
                   {"buttons": 12, "axes": 3, "hats": 1, "axisIds": [1, 2, 7]}})
            .to_string(),
        )
        .unwrap();
        assert_eq!(
            known_controls(&folder),
            KnownControls::full(vec![1, 2, 7], 12, 1)
        );
        // A ticked or named control the stored numbers leave out is listed all the same.
        store_controls(&base, "Stick", &a, "Stick", (3, 8, 1));
        assert_eq!(known_controls(&folder).buttons, vec![1, 2, 3, 4, 9]);
    }

    /// 03 S150: an edit of a stick that isn't plugged in never goes to the folder of a connected
    /// stick of the same name: by the numbered name its windows use, and by the plain name with
    /// its twin name kept.
    #[test]
    fn an_unplugged_twins_folder_is_never_the_connected_twins() {
        let base = temp_folder("dir-off-twin");
        let here = stored_guid_key(STICK);
        let away = stored_guid_key(OTHER);
        let doc = || Some(json!({"device": "Pilot", "claim": {"buttons": [1]}}));
        put_folder(&base, "Pilot", &here, "Pilot", doc());
        put_folder(&base, "Pilot (2)", &away, "Pilot (2)", doc());
        let mut ctx = DeviceContext {
            sticks: vec![connected("Pilot", &here)],
            ..DeviceContext::default()
        };
        assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
        let folders = read_folders(&base);
        assert_eq!(
            numbered_folder_name(&folders, &away, "Pilot").as_deref(),
            Some("Pilot (2)")
        );
        ctx.twins.insert(away.clone(), "Pilot (2)".into());
        assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
        assert_eq!(dir_for(&base, &ctx, "Pilot", &away), "Pilot (2)");
    }

    /// GC-MODULES-2-1 (list 10, 03 S109), through `find_device_dir`: a stick with a new id takes
    /// a folder by its name only when the folder's own stick is unplugged and its real numbers
    /// of buttons, axes and hats are the same; a folder that stored none is refused only for a
    /// control it claims or names that the stick doesn't have.
    #[test]
    fn a_folder_of_another_stick_is_taken_by_name_only_when_it_fits() {
        let base = temp_folder("dir-fits");
        let a = stored_guid_key(STICK);
        let new = stored_guid_key(OTHER);
        // The leftover folder of a 64-button stick, with its numbers stored.
        let big =
            json!({"device": "Test Stick", "claim": {"buttons": [1, 64], "axes": [1], "hats": []}});
        put_folder(&base, "Test Stick", &a, "Test Stick", Some(big));
        store_controls(&base, "Test Stick", &a, "Test Stick", (64, 6, 2));
        let mut ctx = DeviceContext {
            sticks: vec![connected("Test Stick", &new)],
            ..DeviceContext::default()
        };
        // A new 4-button stick of the same name: not its folder.
        ctx.counts.insert(guid_key(&new), (4, 1, 0));
        assert_eq!(
            dir_for(&base, &ctx, "Test Stick", &new),
            "(new) Test Stick (2)"
        );
        // A new 64-button stick: the same numbers take the folder.
        ctx.counts.insert(guid_key(&new), (64, 6, 2));
        assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
        // The folder's own stick plugged in: never taken, whatever the numbers.
        ctx.sticks.push(connected("Test Stick", &a));
        assert_eq!(
            dir_for(&base, &ctx, "Test Stick", &new),
            "(new) Test Stick (2)"
        );
    }

    /// The same stick comes back with a new id and the user had unticked controls in its
    /// module file: its numbers are the stored ones, so it keeps its folder.
    #[test]
    fn a_stick_with_a_new_id_and_unticked_controls_keeps_its_folder() {
        let base = temp_folder("dir-unticked");
        let a = stored_guid_key(STICK);
        let new = stored_guid_key(OTHER);
        let few =
            json!({"device": "Test Stick", "claim": {"buttons": [1, 2], "axes": [1], "hats": []}});
        put_folder(&base, "Test Stick", &a, "Test Stick", Some(few));
        store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
        let mut ctx = DeviceContext {
            sticks: vec![connected("Test Stick", &new)],
            ..DeviceContext::default()
        };
        ctx.counts.insert(guid_key(&new), (12, 4, 1));
        assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
    }

    /// Two identical sticks plugged in: the second one doesn't take the first one's folder.
    #[test]
    fn two_identical_sticks_each_get_their_own_folder() {
        let base = temp_folder("dir-identical");
        let a = stored_guid_key(STICK);
        let b = stored_guid_key(OTHER);
        put_folder(&base, "Test Stick", &a, "Test Stick", None);
        store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
        let mut ctx = DeviceContext {
            sticks: vec![connected("Test Stick", &a), connected("Test Stick", &b)],
            ..DeviceContext::default()
        };
        ctx.counts.insert(guid_key(&a), (12, 4, 1));
        ctx.counts.insert(guid_key(&b), (12, 4, 1));
        assert_eq!(dir_for(&base, &ctx, "Test Stick", &a), "Test Stick");
        assert_eq!(
            dir_for(&base, &ctx, "Test Stick", &b),
            "(new) Test Stick (2)"
        );
    }

    /// A folder that stored no numbers: it fits unless it claims or names a control the stick
    /// doesn't have; one with no id of its own always fits; a stick whose numbers aren't known
    /// can't contradict.
    #[test]
    fn a_folder_without_stored_numbers_is_refused_only_for_a_missing_control() {
        let base = temp_folder("dir-claims");
        let a = stored_guid_key(STICK);
        let new = stored_guid_key(OTHER);
        let claim = json!({"device": "Test Stick", "claim": {"buttons": [1, 64]}});
        put_folder(&base, "Test Stick", &a, "Test Stick", Some(claim));
        put_folder(
            &base,
            "Named",
            &stored_guid_key(UUID_OSC),
            "Named",
            Some(json!({"claim": {"friendly": {"hat:2": "Top"}}})),
        );
        put_folder(&base, "Idless", "", "Idless", None);
        let folders = read_folders(&base);
        let by = |name: &str| folders.iter().find(|f| f.name == name).unwrap();
        let mut ctx = DeviceContext::default();
        ctx.counts.insert(guid_key(&new), (4, 1, 1));
        assert!(
            !fits_stick(by("Test Stick"), &ctx, &new),
            "claims Button 64"
        );
        assert!(!fits_stick(by("Named"), &ctx, &new), "names Hat 2");
        assert!(fits_stick(by("Idless"), &ctx, &new));
        ctx.counts.insert(guid_key(&new), (64, 1, 2));
        assert!(fits_stick(by("Test Stick"), &ctx, &new));
        assert!(fits_stick(by("Named"), &ctx, &new));
        assert!(fits_stick(
            by("Test Stick"),
            &DeviceContext::default(),
            &new
        ));
    }

    // test_module_lookup_device_first.py: renamed_device_finds_its_folder_by_id,
    // stale_id_does_not_pull_in_another_devices_folder,
    // no_id_match_falls_back_to_the_shown_name,
    // a_folder_of_the_name_holding_another_id_is_not_taken.
    #[test]
    fn a_devices_folder_is_found_by_its_id_then_its_name() {
        let base = temp_folder("dir-first");
        let a = stored_guid_key(STICK);
        let b = stored_guid_key(OTHER);
        put_folder(&base, "VKB EVO OT L", &a, "VKB EVO OT L", None);
        let folders = read_folders(&base);
        let none = DeviceContext::default();
        // Saved under the old name; Windows now reports a new name.
        assert_eq!(
            dir_name(find_device_dir(
                &folders,
                &none,
                "VKBsim Gladiator EVO OT L",
                &a
            )),
            "VKB EVO OT L"
        );
        fs::remove_dir_all(base.join("VKB EVO OT L")).unwrap();

        // Stick A's folder still holds the name Windows gave it before (so the id match is
        // not the device's "own": its name differs, as after a Windows rename).
        put_folder(&base, "Stick A", &a, "Old Stick A", None);
        put_folder(&base, "Stick B", &b, "Stick B", None);
        let folders = read_folders(&base);
        let both = DeviceContext {
            sticks: vec![connected("Stick A", &a), connected("Stick B", &b)],
            ..DeviceContext::default()
        };
        // Stick B passed with Stick A's id: Stick B keeps its own folder.
        assert_eq!(
            dir_name(find_device_dir(&folders, &both, "Stick B", &a)),
            "Stick B"
        );
        assert_eq!(
            dir_name(find_device_dir(&folders, &both, "Stick A", &a)),
            "Stick A"
        );
        // No id: the folder named after the device.
        assert_eq!(
            dir_name(find_device_dir(&folders, &none, "Stick A", "")),
            "Stick A"
        );
        // A device with no folder yet: the name it would get, not made (S54).
        assert_eq!(
            dir_name(find_device_dir(
                &folders,
                &none,
                "New Stick",
                "22222222-a8f5-11f1-8003-444553540000"
            )),
            "(new) New Stick"
        );
        // S132: same shown name, another id -> "<name> (2)".
        assert_eq!(
            dir_name(find_device_dir(
                &folders,
                &none,
                "Stick A",
                "22222222-a8f5-11f1-8003-444553540000"
            )),
            "(new) Stick A (2)"
        );
        // The stale-id filter: another id while a device of this name is connected is
        // dropped, so the folder named after the device is used.
        let only_a = DeviceContext {
            sticks: vec![connected("Stick A", &a)],
            ..DeviceContext::default()
        };
        assert_eq!(
            dir_name(find_device_dir(
                &folders,
                &only_a,
                "Stick A",
                "99999999-0000-0000-0000-000000000000"
            )),
            "Stick A"
        );
        let _ = fs::remove_dir_all(&base);
    }

    // test_device_folders_devices.py: test_twins_get_their_own_folders,
    // test_the_device_whose_id_the_folder_holds_keeps_the_plain_name.
    #[test]
    fn twins_find_their_own_folders() {
        let base = temp_folder("dir-twins");
        let a = stored_guid_key(STICK);
        let b = stored_guid_key(OTHER);
        put_folder(&base, "Test Stick", &a, "Test Stick", None);
        put_folder(&base, "Test Stick (2)", &b, "Test Stick (2)", None);
        let folders = read_folders(&base);
        let twins = HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]);
        let both = DeviceContext {
            sticks: vec![
                connected("Test Stick", &STICK.to_uppercase()),
                connected("Test Stick", &b),
            ],
            twins: twins.clone(),
            ..DeviceContext::default()
        };
        assert_eq!(
            dir_name(find_device_dir(&folders, &both, "Test Stick", &a)),
            "Test Stick"
        );
        assert_eq!(
            dir_name(find_device_dir(&folders, &both, "Test Stick", &b)),
            "Test Stick (2)"
        );
        assert_eq!(both.shown_name_of("Test Stick", &b), "Test Stick (2)");
        // The unplugged twin finds its own folder, never the other's (10 S41).
        let one_left = DeviceContext {
            sticks: vec![connected("Test Stick", &a)],
            twins,
            ..DeviceContext::default()
        };
        assert_eq!(
            dir_name(find_device_dir(&folders, &one_left, "Test Stick", &b)),
            "Test Stick (2)"
        );
        // The twin name only counts while its base name still matches (02 S16).
        let renamed = DeviceContext {
            sticks: vec![connected("Other Name", &b)],
            twins: HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]),
            ..DeviceContext::default()
        };
        assert_eq!(renamed.shown_name_of("Other Name", &b), "Other Name");
        let _ = fs::remove_dir_all(&base);
    }

    // test_device_folders_devices.py::test_a_scan_after_an_outside_name_change_syncs_the_folder:
    // a folder named after the device's alias is used while it holds no id.
    #[test]
    fn an_alias_names_the_devices_folder() {
        let base = temp_folder("dir-alias");
        let a = stored_guid_key(STICK);
        put_folder(&base, "Renamed Outside", "", "", None);
        let folders = read_folders(&base);
        let plain = DeviceContext {
            sticks: vec![connected("Test Stick", &a)],
            ..DeviceContext::default()
        };
        assert_eq!(
            dir_name(find_device_dir(&folders, &plain, "Test Stick", &a)),
            "(new) Test Stick"
        );
        let aliased = DeviceContext {
            aliases: HashMap::from([(STICK.to_owned(), " Renamed Outside ".to_owned())]),
            ..plain
        };
        assert_eq!(aliased.shown_name_of("Test Stick", &a), "Renamed Outside");
        assert_eq!(
            dir_name(find_device_dir(&folders, &aliased, "Test Stick", &a)),
            "Renamed Outside"
        );
        let _ = fs::remove_dir_all(&base);
    }

    // test_device_folders (id_key / shown_name_of): the built-ins have fixed ids and names.
    #[test]
    fn built_in_devices_have_fixed_ids_and_names() {
        let ctx = DeviceContext::default();
        assert_eq!(ctx.id_key("Keyboard", ""), stored_guid_key(UUID_KEYBOARD));
        assert_eq!(ctx.id_key("osc", ""), stored_guid_key(UUID_OSC));
        assert_eq!(
            ctx.id_key("Logical Device", ""),
            stored_guid_key(UUID_LOGICAL_DEVICE)
        );
        assert_eq!(ctx.id_key("vJoy 1", ""), "name:vjoy_1");
        assert_eq!(
            ctx.id_key("Xbox 360 Controller", ""),
            stored_guid_key(UUID_XBOX_TAB)
        );
        assert_eq!(ctx.id_key("Test Stick", STICK), stored_guid_key(STICK));
        assert_eq!(ctx.id_key("Test Stick", ""), "name:test_stick");
        assert_eq!(ctx.shown_name_of("keyboard", ""), "Keyboard");
        assert_eq!(ctx.shown_name_of("vJoy 2", ""), "vJoy 2");
        assert_eq!(folder_name_for("CON"), "CON_");
        assert_eq!(folder_name_for("Cache"), "Cache_");
        assert_eq!(folder_name_for("a:b."), "a_b_");
        assert_eq!(numbered("Stick", 2), "Stick (2)");
    }

    // The gate and the curves find a stick's module through the same lookup.
    #[test]
    fn the_gate_uses_twin_names_and_aliases() {
        let base = temp_folder("gate-lookup");
        let a = stored_guid_key(STICK);
        put_folder(
            &base,
            "Pilot Stick",
            &a,
            "Pilot Stick",
            Some(json!({"device": "Pilot Stick", "boundGuidLocal": a,
                        "claim": {"buttons": [4]}, "calibration": {"1": [0, 10, 10, 100, true]}})),
        );
        let sources = GateSources {
            sticks: vec![connected("Test Stick", STICK)],
            aliases: HashMap::from([(a.clone(), "Pilot Stick".to_owned())]),
            ..GateSources::default()
        };
        let modules = InputModules::new();
        modules.reload(&base, &sources, None);
        assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(4)));
        assert_eq!(modules.calibrate(STICK, 1, 100), 1.0);
        let _ = fs::remove_dir_all(&base);
    }

    // calibration._as_tuple / values_for_device: the module's curve, else the older data's,
    // else the default; a curve is looked up as str(int(axis)).
    // HANG-FIX: the older data's curve is read once per (device, axis), not per event or per
    // watch poll (Python `calibration.py` caches them; its reach is any device and axis).
    // Fails on the old code: `curve` called the fallback on every call (one Config read each).
    #[test]
    fn the_older_data_is_read_once_per_device_and_axis() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&calls);
        let older: CalibrationFallback = Arc::new(move |_, axis| {
            counted.fetch_add(1, Ordering::SeqCst);
            (axis == 1).then_some(Curve {
                low: 0,
                center_low: 0,
                center_high: 0,
                high: 100,
                with_center: false,
            })
        });
        let base = temp_folder("cal-once");
        let inputs = InputModules::new();
        inputs.reload(
            &base,
            &GateSources {
                sticks: vec![stick()],
                ..GateSources::default()
            },
            Some(older),
        );
        let other = "7e570001-0001-7e57-7e57-0000000000ff";
        assert_eq!(calls.load(Ordering::SeqCst), 0, "nothing is read at build");
        for _ in 0..50 {
            assert_eq!(inputs.calibrate(STICK, 1, 50), 0.0);
            assert_eq!(inputs.calibrated(STICK, 1, 100), 1.0);
            assert_eq!(inputs.calibrated(STICK, 2, 32767), 1.0);
            // A device that is not a connected stick has the fallback too (Python's reach).
            assert_eq!(inputs.calibrated(other, 1, 100), 1.0);
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            3,
            "one call per (device, axis)"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn calibration_order_is_module_then_older_data_then_default() {
        let base = temp_folder("cal-order");
        write_module(
            &base,
            "Test Stick",
            json!({"device": "Test Stick", "boundGuidLocal": stored_guid_key(STICK),
                   "calibration": {"01": [0, 10, 10, 100, true], "2": [0, 10, 10, 100, true],
                                   "3": [0, 10, 10, 100, "x"], "4": [0, 200, 200, 100, true]}}),
            Some(&stored_guid_key(STICK)),
        );
        let older: CalibrationFallback = Arc::new(|_, axis| {
            (axis != 6).then_some(Curve {
                low: 0,
                center_low: 0,
                center_high: 0,
                high: 1000,
                with_center: false,
            })
        });
        let curves = Calibrations::build(&read_modules(&base), &[stick()], Some(older));
        // "01" is not axis 1: the older data's curve.
        assert_eq!(curves.apply(STICK, 1, 500), 0.0);
        assert_eq!(curves.apply(STICK, 2, 100), 1.0);
        // A truthy "x" is with centre; an unusable curve (centre outside) is dropped.
        assert_eq!(curves.apply(STICK, 3, 100), 1.0);
        assert_eq!(curves.apply(STICK, 4, 500), 0.0);
        // No usable curve anywhere: the default.
        assert_eq!(curves.apply(STICK, 6, 32767), 1.0);
        let _ = fs::remove_dir_all(&base);
    }

    // The gate and curves reload on config, profile and device changes (the signals).
    #[test]
    fn the_reload_triggers_read_the_files_and_devices_again() {
        let base = temp_folder("triggers");
        write_module(
            &base,
            "Test Stick",
            json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
            Some(&stored_guid_key(STICK)),
        );
        let modules = InputModules::new();
        assert!(
            !modules.on_config_changed(),
            "nothing to read before configure"
        );
        let plugged = Arc::new(Mutex::new(Vec::<ConnectedDevice>::new()));
        let seen = plugged.clone();
        modules.configure(
            &base,
            Arc::new(move || GateSources {
                sticks: lock(&seen).clone(),
                ..GateSources::default()
            }),
            None,
        );
        let button = InputId::Index(2);
        assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
        lock(&plugged).push(stick());
        assert!(modules.on_device_change());
        assert!(modules.allows(STICK, InputType::JoystickButton, &button));
        write_module(
            &base,
            "Test Stick",
            json!({"device": "Test Stick", "claim": {"buttons": [3]}}),
            Some(&stored_guid_key(STICK)),
        );
        assert!(modules.on_config_changed());
        assert!(!modules.allows(STICK, InputType::JoystickButton, &button));
        assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(3)));
        assert!(modules.on_profile_changed());
        let _ = fs::remove_dir_all(&base);
    }

    // event_handler.axis_value (D-02-Q7): an axis that hasn't moved is read from the driver
    // once; one that has is not.
    #[test]
    fn an_axis_that_has_not_moved_is_read_from_the_driver_once() {
        let modules = InputModules::new();
        assert!(!modules.axis_seen(STICK, 1));
        assert_eq!(modules.first_axis_read(STICK, 1, || 32767), Some(1.0));
        assert_eq!(
            modules.first_axis_read(STICK, 1, || panic!("asked twice")),
            None
        );
        assert_eq!(modules.calibrate(STICK, 2, 0), 0.0);
        assert_eq!(
            modules.first_axis_read(STICK, 2, || panic!("moved already")),
            None
        );
        modules.forget_seen();
        assert!(!modules.axis_seen(STICK, 1));
    }

    // claim.claim_friendly: OSC's names are by input uid.
    #[test]
    fn osc_names_are_by_input_uid() {
        let osc = Claim::read(&doc(json!({"claim": {"buttons": [1],
            "friendly": {"osc:u-1": " Fire ", "button:1": "Wrong"}}})));
        let uid_of =
            |kind: Kind, id: u32| (kind == Kind::Button && id == 1).then(|| "u-1".to_owned());
        assert_eq!(osc.friendly_with(Kind::Button, 1, &uid_of), "Fire");
        assert_eq!(osc.friendly_with(Kind::Button, 2, &uid_of), "");
        assert_eq!(osc.friendly(Kind::Button, 1), "");
        let plain = Claim::read(&doc(json!({"claim": {"friendly": {"axis:2": " Roll "}}})));
        assert_eq!(plain.friendly_with(Kind::Axis, 2, &uid_of), "Roll");
        assert_eq!(plain.friendly(Kind::Axis, 2), "Roll");
    }

    // ---- Notices, trace lines, linear axis ----

    fn collect_notices(r: &Rig) -> Arc<Mutex<Vec<Notice>>> {
        let notices = Arc::new(Mutex::new(Vec::new()));
        let sink = notices.clone();
        r.module
            .set_notice_sink(Arc::new(move |n: &Notice| lock(&sink).push(n.clone())));
        notices
    }

    fn errors(notices: &Arc<Mutex<Vec<Notice>>>) -> Vec<(String, String)> {
        lock(notices)
            .iter()
            .filter_map(|n| match n {
                Notice::Error { title, detail } => Some((title.clone(), detail.clone())),
                Notice::CantSendChanged => None,
            })
            .collect()
    }

    // test_device_fixes.py: test_busy_vjoy_is_told_once_and_retried_every_few_seconds,
    // test_a_new_run_tells_again.
    #[test]
    fn a_busy_vjoy_is_told_once_per_run() {
        let mut r = rig("busy-notice");
        let notices = collect_notices(&r);
        lock(&r.devices.busy).insert(1);
        r.module.run_started(r.scope.clone());
        for _ in 0..50 {
            assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        }
        let told = errors(&notices);
        assert_eq!(
            told,
            vec![(
                "vJoy 1 is in use by another program.".to_owned(),
                "Its outputs won't move until that program lets it go.".to_owned()
            )]
        );
        r.module.run_stopped();
        r.scope.stop();
        r.scope.begin();
        r.module.run_started(r.scope.clone());
        assert_eq!(errors(&notices).len(), 2, "a new Run tells again");
    }

    // test_device_fixes.py::test_other_vjoy_failures_are_not_called_in_use: no window notice.
    #[test]
    fn other_failures_send_no_error_notice() {
        let r = rig("fail-notice");
        let notices = collect_notices(&r);
        r.module.run_started(r.scope.clone());
        assert!(errors(&notices).is_empty());
    }

    // output._open_vjoy / clear_blocked_log (06 S47): a vJoy the driver turned off sends the
    // can't-send notice once, again when it is back on, and at Stop.
    #[test]
    fn a_turned_off_vjoy_sends_the_cant_send_notice() {
        let mut r = rig("off-notice");
        r.module.run_started(r.scope.clone());
        lock(&r.devices.driver_off).insert(2);
        let notices = collect_notices(&r);
        r.module.run_started(r.scope.clone());
        r.module.run_stopped();
        lock(&notices).clear();
        // vJoy 1: claimed, the driver turns it off before the first write of this Run.
        r.scope.stop();
        r.scope.begin();
        r.module.run_started(r.scope.clone());
        r.module.run_stopped();
        r.module.run_started(r.scope.clone());
        lock(&r.devices.driver_off).insert(1);
        r.module.run_stopped();
        lock(&notices).clear();
        r.module.run_started(r.scope.clone());
        let count = |notices: &Arc<Mutex<Vec<Notice>>>| {
            lock(notices)
                .iter()
                .filter(|n| **n == Notice::CantSendChanged)
                .count()
        };
        // run_started refreshes (one notice) and finds vJoy 1 off (one more, once).
        assert_eq!(count(&notices), 2);
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        assert_eq!(count(&notices), 2, "said once");
        assert!(matches!(
            r.module.write_vjoy_outcome(1, VJoyWrite::Button(1, true)),
            WriteOutcome::Missing(m) if m == "vJoy 1 is not available"
        ));
        lock(&r.devices.driver_off).clear();
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        assert_eq!(count(&notices), 3, "back on");
        lock(&r.devices.driver_off).insert(1);
        r.module.run_stopped();
        r.clock.step(Duration::from_secs(10));
    }

    // output.refresh / notify_cant_send: the claim cache is dropped and the notice goes out.
    #[test]
    fn refresh_and_notify_send_the_cant_send_notice() {
        let r = rig("refresh-notice");
        let notices = collect_notices(&r);
        r.module.refresh();
        r.module.notify_cant_send();
        assert_eq!(
            *lock(&notices),
            vec![Notice::CantSendChanged, Notice::CantSendChanged]
        );
        // A read never sends one.
        r.module.vjoy_claim(1);
        assert_eq!(lock(&notices).len(), 2);
    }

    fn tracing_rig(tag: &str) -> (Rig, Tracer, trace::DeviceKey) {
        let r = rig(tag);
        let tracer = Tracer::new(Arc::new(r.clock.clone()), None);
        r.module.trace_tap().set_tracer(tracer.clone());
        let device = trace::parse_uuid(STICK).unwrap();
        tracer.set_tick(device, trace::Kind::Button, 5, true);
        tracer.set_enabled(true);
        (r, tracer, device)
    }

    fn lines_of(tracer: &Tracer, point: &str) -> Vec<(String, String)> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == point)
            .map(|l| (l.control, l.detail))
            .collect()
    }

    // test_trace_taps_in.py / trace.output: the OUTPUT and BLOCKED lines follow a ticked input.
    #[test]
    fn a_vjoy_write_is_traced_for_a_ticked_input() {
        let (mut r, tracer, device) = tracing_rig("trace-output");
        r.module.run_started(r.scope.clone());
        trace::begin_input(device, trace::Kind::Button, 5);
        r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
        r.module.write_vjoy(1, VJoyWrite::Axis(6, 0.5));
        r.module.write_vjoy(1, VJoyWrite::Button(2, true));
        r.module.write_vjoy(1, VJoyWrite::Button(7, true));
        r.module
            .write_vjoy(1, VJoyWrite::Hat(5, HatDirection::North));
        trace::end_input();
        assert_eq!(
            lines_of(&tracer, trace::OUTPUT),
            vec![
                (
                    format!("{STICK} Button 5"),
                    "vJoy 1 axis X = +0.500 · written".to_owned()
                ),
                (
                    format!("{STICK} Button 5"),
                    "vJoy 1 Button 2 = True · written".to_owned()
                ),
            ]
        );
        assert_eq!(
            lines_of(&tracer, trace::BLOCKED),
            vec![
                (
                    format!("{STICK} Button 5"),
                    "vJoy 1 axis Z Rotation = +0.500 · blocked (not claimed by the vJoy 1 module)"
                        .to_owned()
                ),
                (
                    format!("{STICK} Button 5"),
                    "vJoy 1 Button 7 = True · blocked (not claimed by the vJoy 1 module)"
                        .to_owned()
                ),
                (
                    format!("{STICK} Button 5"),
                    "vJoy 1 Hat 5 = HatDirection.North · missing (vJoy 1 has no hat 5)".to_owned()
                ),
            ]
        );
        // No input being handled: nothing is traced.
        let before = tracer.lines().len();
        r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.25));
        assert_eq!(tracer.lines().len(), before);
        // The app's names for the control column.
        r.module
            .trace_tap()
            .set_labeler(Arc::new(|_, kind, n| format!("Stick {} {n}", kind.text())));
        trace::begin_input(device, trace::Kind::Button, 5);
        r.module.write_vjoy(1, VJoyWrite::Button(1, false));
        trace::end_input();
        assert_eq!(
            lines_of(&tracer, trace::OUTPUT).last().unwrap().0,
            "Stick Button 5"
        );
    }

    // 01 S179: the first output write after an event's dispatch ends its end-to-end time;
    // the next writes of the same event add nothing.
    #[test]
    fn the_first_output_write_ends_the_end_to_end_hop() {
        use crate::event::{Event, InputId, InputType, InputValue};
        use crate::trace_timing::{counter, RxStamp};
        let (mut r, tracer, _) = tracing_rig("timing-output");
        tracer.set_timing(true);
        r.module.run_started(r.scope.clone());
        let mut e = Event::new(
            InputType::JoystickButton,
            InputId::Index(5),
            STICK,
            InputValue::Button(true),
        );
        let t0 = counter();
        e.t_rx = Some(RxStamp(t0, t0 + 1_000));
        tracer.timing_dispatch(&e);
        tracer.timing_begin(&e);
        r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.5));
        r.module.write_vjoy(1, VJoyWrite::Button(2, true));
        tracer.timing_end();
        r.clock.step(Duration::from_secs(10));
        let line = lines_of(&tracer, trace::TIMING).remove(0).1;
        assert!(line.contains("end to end median"), "{line}");
        assert!(line.contains("1 events"), "{line}");
    }

    // test_trace_additions.py::test_a_keep_alive_reset_writes_an_output_trace_line.
    #[test]
    fn a_keep_alive_reset_is_traced() {
        let (r, tracer, _) = tracing_rig("trace-keep-alive");
        r.module.set_keep_alive(true);
        r.module.run_started(r.scope.clone());
        let token = lock(&r.module.state).keep_alive[&1].0;
        r.clock.step(Duration::from_secs(60));
        r.module.keep_alive_check(1, token);
        assert_eq!(
            lines_of(&tracer, trace::OUTPUT),
            vec![(
                "vjoy 1".to_owned(),
                "vJoy 1 keep-alive reset (idle 60 s)".to_owned()
            )]
        );
    }

    // test_trace_rest_on_stop.py::test_stop_rest_is_not_out_of_step: the rest on Stop counts
    // as written.
    #[test]
    fn stop_rests_the_trace_of_released_devices() {
        let (mut r, tracer, device) = tracing_rig("trace-rested");
        r.module.run_started(r.scope.clone());
        trace::begin_input(device, trace::Kind::Button, 5);
        r.module.write_vjoy(1, VJoyWrite::Axis(1, 0.913));
        trace::end_input();
        assert_eq!(
            tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0,
            0.913
        );
        r.module.run_stopped();
        assert_eq!(tracer.last_written(1, trace::Kind::Axis, 1).unwrap().0, 0.0);
    }

    // test_trace_taps_in.py::test_an_unclaimed_ticked_input_is_traced_as_dropped.
    #[test]
    fn an_unclaimed_ticked_input_is_traced_as_dropped() {
        let base = temp_folder("trace-dropped");
        let modules = InputModules::new();
        modules.reload(&base, &GateSources::default(), None);
        let tracer = Tracer::new(
            Arc::new(VirtualClock::new(
                SystemTime::UNIX_EPOCH,
                Duration::from_secs(1000),
            )),
            None,
        );
        modules.trace_tap().set_tracer(tracer.clone());
        let device = trace::parse_uuid(STICK).unwrap();
        tracer.set_tick(device, trace::Kind::Button, 5, true);
        tracer.set_enabled(true);
        let button = |n| InputId::Index(n);
        assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(5)));
        assert!(!modules.forward_joystick(STICK, InputType::JoystickButton, &button(6)));
        assert!(modules.forward_joystick(UUID_OSC, InputType::JoystickButton, &button(5)));
        assert_eq!(
            lines_of(&tracer, trace::WIRING),
            vec![(
                format!("{STICK} Button 5"),
                "not claimed, dropped".to_owned()
            )]
        );
        let _ = fs::remove_dir_all(&base);
    }

    // test_output_guards.py: test_linear_axis_write_unclaimed_opens_no_device,
    // test_linear_axis_write_claimed_is_sent.
    #[test]
    fn a_linear_axis_write_opens_a_device_only_for_a_claimed_axis() {
        let r = rig("linear");
        r.module.run_started(r.scope.clone());
        let opened = *lock(&r.devices.acquired);
        assert!(
            !r.module.write_vjoy_axis_linear(2, 1, 0.5),
            "vJoy 2 claims nothing"
        );
        assert_eq!(*lock(&r.devices.acquired), opened);
        assert_eq!(r.module.linear_axis_id(2, 1), None);
        // vJoy 1 claims axis 1 only; its axes are 1, 2, 6.
        assert_eq!(r.module.linear_axis_id(1, 3), Some(6));
        assert_eq!(r.module.linear_axis_id(1, 4), None);
        assert!(r.module.write_vjoy_axis_linear(1, 1, 0.5));
        assert!(
            !r.module.write_vjoy_axis_linear(1, 3, 0.5),
            "axis 6 is not claimed"
        );
        assert_eq!(*lock(&r.devices.writes), vec![(1, VJoyWrite::Axis(1, 0.5))]);
    }

    // test_vjoy_keep_alive_option.py: a device held when the option is turned on arms its
    // keep-alive at its next write (Python re-arms on every open call).
    #[test]
    fn the_option_turned_on_mid_run_arms_at_the_next_write() {
        let mut r = rig("keep-mid");
        r.module.run_started(r.scope.clone());
        r.module.set_keep_alive(true);
        assert!(r.module.keep_alive_armed().is_empty());
        r.module.write_vjoy(1, VJoyWrite::Button(1, true));
        assert_eq!(r.module.keep_alive_armed(), vec![1]);
        r.module.write_vjoy(1, VJoyWrite::Button(1, false));
        assert_eq!(lock(&r.host.delays).len(), 1, "one timer per device");
    }

    // test_output_guards.py: test_script_axis_lookup_unclaimed_opens_no_device,
    // test_linear_axis_write_claimed_is_sent; ScriptVJoy reads and writes go through the
    // output module.
    #[test]
    fn the_script_vjoy_goes_through_the_output_module() {
        let r = rig("script-vjoy");
        let (vjoy, failures) = script_vjoy(&r);
        // Not running: a write is blocked and a read is neutral.
        let button = vjoy.device(1).button(1);
        button.set_pressed(true);
        assert!(!button.is_pressed());
        assert!(lock(&r.devices.writes).is_empty());
        r.module.run_started(r.scope.clone());
        button.set_pressed(true);
        assert!(button.is_pressed());
        // Unclaimed: blocked; the linear lookup of an unclaimed device opens nothing.
        vjoy.device(1).button(7).set_pressed(true);
        assert!(!vjoy.device(1).button(7).is_pressed());
        let opened = *lock(&r.devices.acquired);
        let axis = vjoy.device(2).axis(None, Some(1));
        axis.set_value(0.5);
        assert_eq!(axis.value(), 0.0);
        assert_eq!(*lock(&r.devices.acquired), opened);
        // By place in the axis list: the first axis is id 1, claimed.
        let first = vjoy.device(1).axis(None, Some(1));
        first.set_value(0.5);
        assert_eq!(
            *lock(&r.devices.writes).last().unwrap(),
            (1, VJoyWrite::Axis(1, 0.5))
        );
        // The third place is axis 6, not claimed: blocked.
        vjoy.device(1).axis(None, Some(3)).set_value(0.5);
        assert_eq!(lock(&r.devices.writes).len(), 2);
        vjoy.device(1).hat(1).set_direction(HatDirection::North);
        assert_eq!(vjoy.device(1).hat(1).direction(), HatDirection::Center);
        assert!(
            lock(&failures).is_empty(),
            "blocked or missing is no driver failure"
        );
    }

    type Failures = Arc<Mutex<Vec<String>>>;

    /// A script's vJoy object and the driver failures it told.
    fn script_vjoy(r: &Rig) -> (ScriptVJoy, Failures) {
        let failures = Failures::default();
        let sink = Arc::clone(&failures);
        let vjoy = ScriptVJoy::new(
            r.module.clone(),
            Arc::new(move |reason| lock(&sink).push(reason)),
        );
        (vjoy, failures)
    }

    // 114 (06 Q10): a script's read or write tells a driver that can't open the device or
    // refuses a write; a device in use by another program, one the driver doesn't list and an
    // unclaimed output don't.
    #[test]
    fn a_script_is_told_only_of_a_failing_vjoy_driver() {
        let button = InputType::JoystickButton;
        let mut r = rig("script-failure");
        let (vjoy, failures) = script_vjoy(&r);
        let told = || std::mem::take(&mut *lock(&failures));
        *lock(&r.devices.failing) = Some("broken".into());
        r.module.run_started(r.scope.clone());
        let reason = "vJoy 1 unavailable: broken".to_owned();
        assert!(!vjoy.device(1).button(1).is_pressed());
        assert_eq!(told(), std::slice::from_ref(&reason), "a read");
        vjoy.device(1).button(1).set_pressed(true);
        assert_eq!(told(), std::slice::from_ref(&reason), "a write");
        vjoy.device(1).axis(None, Some(1));
        assert_eq!(
            told(),
            std::slice::from_ref(&reason),
            "an axis by its place"
        );
        assert_eq!(r.module.vjoy_failure(1, button, 1), Some(reason));
        assert_eq!(r.module.vjoy_failure(1, button, 7), None, "not claimed");
        vjoy.device(1).button(7).set_pressed(true);
        // Turned off in the vJoy configuration: missing.
        lock(&r.devices.driver_off).insert(1);
        assert_eq!(r.module.vjoy_failure(1, button, 1), None);
        vjoy.device(1).button(1).set_pressed(true);
        lock(&r.devices.driver_off).clear();
        assert!(told().is_empty());
        // It opens again: nothing to tell; then the driver refuses a write.
        *lock(&r.devices.failing) = None;
        r.clock.step(Duration::from_secs(60));
        assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
        assert!(vjoy.device(1).button(1).is_pressed());
        assert!(told().is_empty());
        *lock(&r.devices.failing) = Some("refused".into());
        vjoy.device(1).button(1).set_pressed(false);
        assert_eq!(told(), ["refused".to_owned()]);
        // Turned off in the vJoy configuration while the program holds it: the refused write
        // is a missing device, not a failing driver.
        lock(&r.devices.driver_off).insert(1);
        vjoy.device(1).button(1).set_pressed(true);
        assert!(told().is_empty(), "turned off while held");
        lock(&r.devices.driver_off).clear();
        r.module.run_stopped();
        // A failed open, then another program takes the device: in use, not failing.
        *lock(&r.devices.failing) = Some("broken".into());
        r.module.run_started(r.scope.clone());
        r.clock.step(Duration::from_secs(60));
        vjoy.device(1).button(1).set_pressed(true);
        assert_eq!(told().len(), 1, "a failed open is told");
        lock(&r.devices.busy).insert(1);
        assert_eq!(r.module.vjoy_failure(1, button, 1), None, "held elsewhere");
        lock(&r.devices.busy).clear();
        r.module.run_stopped();
        // In use by another program: it keeps its own message.
        *lock(&r.devices.failing) = None;
        lock(&r.devices.busy).insert(1);
        r.module.run_started(r.scope.clone());
        vjoy.device(1).button(1).set_pressed(true);
        assert!(!vjoy.device(1).button(1).is_pressed());
        assert!(told().is_empty());
        assert!(r.module.vjoy_busy_told(1));
    }

    // D1: the output module counts who holds a button; a script's release lets go at once and
    // a holder's later release then changes nothing; no hold outlives the devices' release.
    #[test]
    fn a_held_button_lets_go_with_its_last_holder_or_a_script() {
        let mut r = rig("button-holds");
        let (vjoy, _) = script_vjoy(&r);
        r.module.run_started(r.scope.clone());
        let script = vjoy.device(1).button(1);
        assert!(r.module.hold_vjoy_button(1, 1, 10, true));
        assert!(r.module.hold_vjoy_button(1, 1, 11, true));
        assert!(r.module.hold_vjoy_button(1, 2, 10, true), "its own count");
        assert!(r.module.hold_vjoy_button(1, 1, 10, false));
        assert!(script.is_pressed(), "11 still holds it");
        assert!(r.module.hold_vjoy_button(1, 1, 11, false));
        assert!(!script.is_pressed());
        assert!(vjoy.device(1).button(2).is_pressed());
        // The script lets go, then presses: the holder's release is past.
        r.module.hold_vjoy_button(1, 1, 10, true);
        script.set_pressed(false);
        assert!(!script.is_pressed());
        script.set_pressed(true);
        r.module.hold_vjoy_button(1, 1, 10, false);
        assert!(script.is_pressed());
        // A press that wasn't written holds nothing.
        *lock(&r.devices.failing) = Some("refused".into());
        assert!(!r.module.hold_vjoy_button(1, 1, 12, true));
        *lock(&r.devices.failing) = None;
        r.module.hold_vjoy_button(1, 1, 10, true);
        r.module.hold_vjoy_button(1, 1, 10, false);
        assert!(!script.is_pressed());
        // The vJoy devices changed: released, with every hold.
        r.module.hold_vjoy_button(1, 1, 10, true);
        r.module.reset_vjoy();
        r.module.hold_vjoy_button(1, 1, 11, true);
        r.module.hold_vjoy_button(1, 1, 11, false);
        assert!(!script.is_pressed());
    }

    // 05 S185, S186, 06 S195: the output module holds hat directions and axis ends from
    // buttons: two cardinal neighbours give the diagonal, a release returns to what is still
    // held, a script's write overrules, and no hold outlives Stop's forgetting.
    #[test]
    fn hat_directions_and_axis_ends_held_by_buttons() {
        let mut r = rig("value-holds");
        let (vjoy, _) = script_vjoy(&r);
        r.module.run_started(r.scope.clone());
        // The fake device lists no hats, so a hat reads centred: check what is written.
        let hat = vjoy.device(1).hat(1);
        let last = |r: &Rig| lock(&r.devices.writes).last().cloned();
        let wrote = |d: HatDirection| Some((1, VJoyWrite::Hat(1, d)));
        let north = VJoyHold::Hat(1, HatDirection::North);
        let east = VJoyHold::Hat(1, HatDirection::East);
        assert!(r.module.hold_vjoy_value(1, north, 10, true));
        assert_eq!(last(&r), wrote(HatDirection::North));
        assert!(r.module.hold_vjoy_value(1, east, 11, true));
        assert_eq!(last(&r), wrote(HatDirection::NorthEast));
        assert!(r.module.hold_vjoy_value(1, north, 10, false));
        assert_eq!(last(&r), wrote(HatDirection::East));
        assert!(r.module.hold_vjoy_value(1, east, 11, false));
        assert_eq!(last(&r), wrote(HatDirection::Center));
        // A script's write overrules: the holder's release changes nothing.
        r.module.hold_vjoy_value(1, north, 10, true);
        hat.set_direction(HatDirection::South);
        assert_eq!(last(&r), wrote(HatDirection::South));
        let writes = lock(&r.devices.writes).len();
        r.module.hold_vjoy_value(1, north, 10, false);
        assert_eq!(
            lock(&r.devices.writes).len(),
            writes,
            "the release wrote nothing"
        );
        // An axis end; Stop (and Pause) forget the holds: the forgotten one is not returned to.
        // (Checked by what is written, as for the hat: the fake device reads nothing back.)
        let axis_at = |r: &Rig| match lock(&r.devices.writes).last() {
            Some((1, VJoyWrite::Axis(1, v))) => Some(*v),
            _ => None,
        };
        r.module
            .hold_vjoy_value(1, VJoyHold::Axis(1, 1.0), 10, true);
        assert_eq!(axis_at(&r), Some(1.0));
        r.module.forget_vjoy_holds();
        r.module
            .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, true);
        assert_eq!(axis_at(&r), Some(-1.0));
        r.module
            .hold_vjoy_value(1, VJoyHold::Axis(1, -1.0), 11, false);
        assert_eq!(
            axis_at(&r),
            Some(0.0),
            "back to the middle, not to the forgotten +1"
        );
    }

    // trace.output: the last value written is kept for buttons too (a bool is a number in
    // Python), not for hats.
    #[test]
    fn the_trace_keeps_the_last_button_written() {
        let (mut r, tracer, _) = tracing_rig("trace-button-last");
        r.module.run_started(r.scope.clone());
        r.module.write_vjoy(1, VJoyWrite::Button(2, true));
        assert_eq!(
            tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
            1.0
        );
        r.module.write_vjoy(1, VJoyWrite::Button(2, false));
        assert_eq!(
            tracer.last_written(1, trace::Kind::Button, 2).unwrap().0,
            0.0
        );
        r.module
            .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
        assert!(tracer.last_written(1, trace::Kind::Hat, 1).is_none());
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn read_object_reads_python_only_values() {
        let dir = std::env::temp_dir().join(format!("gp-json-readers-mod-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("module.json");
        std::fs::write(
            &path,
            r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#,
        )
        .unwrap();
        assert!(read_object(&path).is_some());
        assert!(read_json_quiet(&path).contains_key("a"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod parity_tests;
