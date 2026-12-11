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
use crate::event::{HatDirection, InputId, InputType, InputValue, UUID_LOGICAL_DEVICE};
use crate::output::{VJoyWrite, VJoyWriter, XboxTarget, XboxValue, XboxWriter};
use crate::run_scope::{ActionTimer, AtStop, RunScope};
use crate::sync::lock;

/// OSC's device id (`gremlin/modules/ids.py` `OSC`).
pub const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
/// A device's module file and id file in its folder (`store.MODULE_FILE`, `ID_FILE`).
pub const MODULE_FILE: &str = "module.json";
pub const ID_FILE: &str = "device.json";
/// The program's own folders in the modules folder, never a device's (`store.RESERVED`).
const RESERVED: [&str; 6] = [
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

    /// The user's name for a claimed input ("" when none; `claim.claim_friendly`). OSC's
    /// names by input uid ("osc:<uid>") need the OSC rows and read as "" here.
    pub fn friendly(&self, kind: Kind, id: u32) -> String {
        if self.friendly.keys().any(|k| k.starts_with("osc:")) {
            return String::new();
        }
        self.friendly
            .get(&format!("{}:{id}", kind.name()))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_owned())
            .unwrap_or_default()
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
}

impl Calibrations {
    /// Each connected stick's curves from its input module (`calibration._source_modules`,
    /// `values_for_device`): none for a stick without one, an output module, or Keyboard,
    /// OSC and Logical Device files.
    pub fn build(
        modules: &[Module],
        sticks: &[ConnectedDevice],
        fallback: Option<CalibrationFallback>,
    ) -> Self {
        let mut curves = HashMap::new();
        for stick in sticks {
            let Some(module) = for_device(modules, &stick.name, &stick.guid) else {
                continue;
            };
            if module.is_output() || is_internal_input_name(&module.slug) {
                continue;
            }
            curves.insert(guid_key(&stick.guid), module.calibration.clone());
        }
        Self { curves, fallback }
    }

    /// The curve of one axis: the module file's, else the fallback's, else the default.
    pub fn curve(&self, device_guid: &str, axis: u32) -> Curve {
        if let Some(curve) = self
            .curves
            .get(&guid_key(device_guid))
            .and_then(|c| c.get(&axis))
        {
            return *curve;
        }
        self.fallback
            .as_ref()
            .and_then(|f| f(device_guid, axis))
            .filter(|c| c.problem().is_none())
            .unwrap_or_default()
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

/// Keyboard, OSC and the Logical Device by folder name (`device_class.is_internal_input`).
fn is_internal_input_name(name: &str) -> bool {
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
                        Some((axis.trim().parse().ok()?, Curve::from_value(curve)?))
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
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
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
fn norm_id(key: &str) -> String {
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

/// A device's folder name from its shown name (`store.folder_name_for`, without the
/// reserved-name suffix).
fn folder_name_for(shown: &str) -> String {
    let text = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = text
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
    if out.ends_with('.') || out.ends_with(' ') {
        out.pop();
        out.push('_');
    }
    if out.is_empty() {
        "Device".to_owned()
    } else {
        out
    }
}

/// The module a connected device uses (`registry.for_device` / `store.device_dir`): the
/// folder holding its id, else the folder named after it whose id is empty or known by
/// name only. Not ported: aliases, twin names and the stale-id filter.
pub fn for_device<'a>(modules: &'a [Module], name: &str, guid: &str) -> Option<&'a Module> {
    let want = norm_id(&stored_guid_key(guid));
    if !want.is_empty() {
        if let Some(found) = modules.iter().find(|m| norm_id(&m.folder_id) == want) {
            return Some(found);
        }
    }
    let folder = folder_name_for(name).to_lowercase();
    modules.iter().find(|m| {
        if m.slug.to_lowercase() != folder {
            return false;
        }
        let held = norm_id(&m.folder_id);
        held.is_empty()
            || want.is_empty()
            || held == want
            || held.starts_with("name:") != want.starts_with("name:")
    })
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
    /// `InputModuleRuntime._read_gate`: the modules bound to a device not connected keep
    /// their claims (an output one blocks its device, unless it is a vJoy read back as an
    /// input); each connected stick uses the module [`for_device`] finds, and only that.
    pub fn build(modules: &[Module], sources: &GateSources) -> Self {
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
            let Some(module) = for_device(modules, &stick.name, &stick.guid) else {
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

/// The input modules as the input thread uses them: the gate and the curves, swapped whole
/// at a reload so a reader never sees half of one (`InputModuleRuntime.reload`).
#[derive(Clone, Default)]
pub struct InputModules {
    current: Arc<Mutex<Arc<(InputGate, Calibrations)>>>,
}

impl InputModules {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the module files in `folder` again (`reload`, `_init_joysticks`).
    pub fn reload(
        &self,
        folder: &Path,
        sources: &GateSources,
        fallback: Option<CalibrationFallback>,
    ) {
        let modules = read_modules(folder);
        let gate = InputGate::build(&modules, sources);
        let curves = Calibrations::build(&modules, &sources.sticks, fallback);
        *lock(&self.current) = Arc::new((gate, curves));
    }

    fn snapshot(&self) -> Arc<(InputGate, Calibrations)> {
        Arc::clone(&lock(&self.current))
    }

    /// A raw axis value of the device as -1..1, calibrated (before the gate, as Python).
    pub fn calibrate(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        self.snapshot().1.apply(device_guid, axis, raw)
    }

    /// Whether the input's module passes it (`InputModuleRuntime.allows`).
    pub fn allows(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        self.snapshot().0.allows(device_guid, input_type, id)
    }

    pub fn gate(&self) -> InputGate {
        self.snapshot().0.clone()
    }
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
    /// The driver lists (has set up) device `vjoy_id` (`vjoy.device_exists`).
    fn listed(&self, vjoy_id: u32) -> bool;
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
    /// Sends what the device holds again (the keep-alive, `VJoy.reset`).
    fn refresh(&self, vjoy_id: u32) -> Result<(), String>;
}

/// Xbox 360 pads (the app implements it over `drivers::xbox_output::XboxOutput` and
/// `drivers::xbox_pad`). No claims: every control passes.
pub trait XboxPads: Send + Sync {
    /// Sets one control of the pad, plugging it in first when needed (`XboxPad.apply`).
    fn apply(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> Result<(), String>;
    /// The pads plugged in now.
    fn plugged(&self) -> Vec<u32>;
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
    xbox_pads: BTreeSet<u32>,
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
        }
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

    /// Reads every output module again now (`output.refresh`, `_refresh_claims`).
    pub fn refresh(&self) {
        let modules = read_modules(&self.folder);
        let mut claims = BTreeMap::new();
        let mut names = BTreeMap::new();
        let mut pads = BTreeSet::new();
        for module in modules.iter().filter(|m| m.is_output()) {
            if is_gremlin_xbox_name(&module.name) {
                pads.insert(xbox_pad_of(&module.name));
                continue;
            }
            let vjoy_id = self.resolve_vjoy_id(&module.name, &module.bound_guid);
            if vjoy_id != 0 && !claims.contains_key(&vjoy_id) {
                claims.insert(vjoy_id, module.claim.clone());
                names.insert(vjoy_id, module.name.clone());
            }
        }
        let now = self.now();
        let mut state = lock(&self.state);
        state.vjoy_claims = claims;
        state.vjoy_names = names;
        state.xbox_pads = pads;
        state.claims_at = Some(now);
    }

    fn refresh_if_old(&self) {
        let at = lock(&self.state).claims_at;
        if at.is_none_or(|at| self.now().saturating_sub(at) >= CLAIM_TTL) {
            self.refresh();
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
        if guess != 0 && self.vjoy.listed(guess) {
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

    /// The pads that are sent to: 1 to the highest pad with its own Xbox output module;
    /// pad 1 is always on (`output.xbox_pads_on`, D-XBOX-PADS).
    pub fn xbox_pads_on(&self) -> Vec<u32> {
        self.refresh_if_old();
        let count = lock(&self.state)
            .xbox_pads
            .iter()
            .max()
            .copied()
            .unwrap_or(1);
        (1..=count.max(1)).collect()
    }

    /// Gremlin holds this vJoy now (`output.vjoy_held`).
    pub fn vjoy_held(&self, vjoy_id: u32) -> bool {
        lock(&self.state).held.contains(&vjoy_id)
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
            (timers, held)
        };
        for timer in timers {
            timer.cancel();
        }
        for &id in &held {
            self.vjoy.relinquish(id);
        }
        let plugged = !self.xbox.plugged().is_empty();
        self.xbox.remove_all();
        let mut state = lock(&self.state);
        if !held.is_empty() || plugged {
            // Releasing a device and removing a pad count as writes (12 S42).
            self.note_write(&mut state);
        }
        state.last_active.clear();
        state.blocked.clear();
        state.failed_at.clear();
        state.told_busy.clear();
        state.vjoy_off.clear();
        state.sending = false;
        state.scope = None;
    }

    /// Opens the device for Gremlin if it isn't held (`output._open_vjoy`); false if that
    /// fails. After a failure it is tried again every few seconds, not on every write.
    fn open_vjoy(&self, vjoy_id: u32) -> bool {
        if self.vjoy_held(vjoy_id) {
            return true;
        }
        if !self.vjoy.listed(vjoy_id) {
            let mut state = lock(&self.state);
            state.vjoy_off.insert(vjoy_id);
            Self::log_once(
                &mut state,
                format!("vjoy-off {vjoy_id}"),
                &format!(
                    "Output blocked: vJoy {vjoy_id} is not available (the vJoy driver \
                     doesn't list it)."
                ),
            );
            return false;
        }
        let now = self.now();
        {
            let mut state = lock(&self.state);
            state.vjoy_off.remove(&vjoy_id);
            if state
                .failed_at
                .get(&vjoy_id)
                .is_some_and(|&at| now.saturating_sub(at) < VJOY_RETRY)
            {
                return false;
            }
        }
        match self.vjoy.acquire(vjoy_id) {
            Ok(()) => {
                let mut state = lock(&self.state);
                if state.failed_at.remove(&vjoy_id).is_some() {
                    log::info!(target: "system", "vJoy {vjoy_id} opened");
                }
                state.held.insert(vjoy_id);
                state.last_active.insert(vjoy_id, now);
                // Acquiring a device counts as a write (12 S42).
                self.note_write(&mut state);
                drop(state);
                self.arm_keep_alive(vjoy_id, None, KEEP_ALIVE);
                true
            }
            Err(error) => {
                let mut state = lock(&self.state);
                state.failed_at.insert(vjoy_id, now);
                let message = match &error {
                    OpenError::Busy(_) => {
                        state.told_busy.insert(vjoy_id);
                        format!(
                            "vJoy {vjoy_id} is in use by another program. Its outputs won't \
                             move until that program lets it go."
                        )
                    }
                    OpenError::Failed(text) => format!("vJoy {vjoy_id} unavailable: {text}"),
                };
                Self::log_once(&mut state, format!("vjoy-open {vjoy_id}"), &message);
                false
            }
        }
    }

    /// A busy vJoy was told about this Run (the window's notice reads it).
    pub fn vjoy_busy_told(&self, vjoy_id: u32) -> bool {
        lock(&self.state).told_busy.contains(&vjoy_id)
    }

    /// Sends a value to a claimed vJoy output (`output._write_vjoy`).
    pub fn write_vjoy_outcome(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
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
        self.note_write(&mut state);
        WriteOutcome::Written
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

    /// Sends a value to an Xbox control (`output.write_xbox`): a pass-through to ViGEm, to
    /// the pads Xbox Setup turned on, only while a Run sends (06 Q19).
    pub fn write_xbox_value(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        if !lock(&self.state).sending {
            return false;
        }
        if !self.xbox_pads_on().contains(&pad_id) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("xbox-off {pad_id}"),
                &format!("Not sent: Xbox pad {pad_id} is off in Xbox Setup"),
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
                    log::debug!(
                        target: "system",
                        "vJoy {vjoy_id} keep-alive reset (idle {} s)",
                        idle.as_secs_f64().round()
                    );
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

impl VJoyWriter for OutputModule {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.write_vjoy_outcome(vjoy_id, write) == WriteOutcome::Written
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
    }

    impl VJoyDevices for FakeDevices {
        fn listed(&self, vjoy_id: u32) -> bool {
            vjoy_id <= 2
        }
        fn vjoy_of_guid(&self, _: &str) -> Option<u32> {
            None
        }
        fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError> {
            if lock(&self.busy).contains(&vjoy_id) {
                return Err(OpenError::Busy("busy".into()));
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
        fn refresh(&self, vjoy_id: u32) -> Result<(), String> {
            lock(&self.refreshed).push(vjoy_id);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakePads {
        sent: Mutex<Vec<(u32, XboxTarget)>>,
        plugged: Mutex<BTreeSet<u32>>,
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
}
