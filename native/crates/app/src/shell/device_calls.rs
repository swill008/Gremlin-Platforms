// SPDX-License-Identifier: GPL-3.0-only

//! The control API's device calls (control API batch 2, `claude/plans/2026-12-19-control-api`
//! CONTRACT-2 and study2-dev.md; spec page 13): which inputs and outputs the module files claim
//! (`claims.list`), changing a module's claim (`module.set`), the axis calibration
//! (`calibration.get`, `calibration.set`, `calibration.save`), HidHide's state read only
//! (`hidhide.state`), the device list in detail (`devices.info`), reading the device list again
//! (`devices.rescan`) and Screen Saver Mode (`ssm.status`, and in test mode only `ssm.test`).
//!
//! Every call goes through the owner that already has the job: the module files
//! (`gremlin_core::modules::read_modules`), the module store's `update_path` with Module
//! Setup's own `apply_claim` (one History entry, "Configure Module"), the Calibration window's
//! backend (`gremlin_ui::calibration::backend`, one History entry per save), the HidHide driver
//! edge (reads only), the device list and the hot-plug's update, and the Screen Saver Mode
//! owner. This file only declares the calls, checks the arguments and shapes the JSON.
//!
//! Safety classes: the reads are plain. `module.set` and `calibration.save` write the user's
//! module file with a History entry (Restore undoes them) and may run while a Run is going
//! (claims and curves take effect at once); `module.set` is `busy` while Module Setup holds an
//! edit of the same device, `refused` for a damaged file and for an Xbox pad module.
//! `devices.rescan` only reads the driver's list again (nothing on the PC is reset or
//! restarted). There is no HidHide change call (5a). `ssm.test` is registered in test mode
//! only (7a): outside it the sequence would switch the user's real displays off.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::auto_mapping::{Limits, MapperWorld};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::history::made_by;
use gremlin_core::modules::{
    guid_key, is_gremlin_xbox_name, read_modules, Claim, Curve, Kind, Module, MODULE_FILE,
};
use gremlin_core::owners::{ConfigOwner, Doc, ModuleStoreOwner};
use gremlin_core::screen_saver::Settings as SsmSettings;
use gremlin_core::sync::lock;
use gremlin_drivers::hidhide::{HidHide, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND};
use gremlin_drivers::hidhide_watch::HidHideWatch;
use gremlin_ui::calibration::{refused_reason, CalibrationBackend, ModuleRow};
use gremlin_ui::driver_input_window::{apply_claim, claim_mismatch, SaveInput, SaveParams};
use serde_json::{json, Map, Value};

use super::info_calls::{bad_args, damaged_modules, matches_module, not_ready, str_arg};
use crate::runtime::devices::{DeviceList, NOTE_LEFT_OUT, NOTE_OWN_PAD};
use crate::test_mode::Engine;

/// Who the module file's History entry names (Module Setup's own Save).
const WHO: &str = "Configure Module";

/// The test countdown `ssm.test start` uses when `seconds` is not given.
const TEST_SECONDS: f64 = 5.0;

/// A curve value must fit what the module file and the capture keep (a 32-bit integer).
const CURVE_MIN: i64 = i32::MIN as i64;
const CURVE_MAX: i64 = i32::MAX as i64;

/// What the calls read from the program. A part that is `None` answers `not_ready` (or, for the
/// HidHide driver, the program's own driver once the program has built it).
/// Runs a read inside the program's own HidHide lock (M14); false when the lock wasn't free in
/// time (the call answers `busy`).
pub(crate) type HidHideExclusive = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

/// How long `hidhide.state` waits for the program's own HidHide check to finish.
const HIDHIDE_WAIT: Duration = Duration::from_secs(2);
/// How long Save Diagnostics' Running now waits for it (01 S254): a moment, so a check that
/// holds the driver never holds the save.
const RUNNING_NOW_WAIT: Duration = Duration::from_millis(250);
/// The Running now file's HidHide section while the program's own HidHide check holds the
/// driver.
pub(crate) const RUNNING_NOW_BUSY: &str = "HidHide was busy, so it wasn't read.";

/// The HidHide watch's check lock as a read's lock, waiting at most `wait` for a check.
fn watch_lock(watch: HidHideWatch, wait: Duration) -> HidHideExclusive {
    Arc::new(move |read: &mut dyn FnMut()| watch.while_idle(wait, read).is_some())
}

pub(crate) struct Parts {
    pub test_mode: bool,
    pub engine: Arc<Engine>,
    /// The device list (`devices.info`).
    pub devices: Option<Arc<DeviceList>>,
    pub modules_dir: Option<PathBuf>,
    /// The settings owner: HidHide's saved setup is read from it.
    pub config: Arc<dyn ConfigOwner>,
    /// The HidHide driver edge; none: the program's own (`tester_wiring::program()`).
    pub hidhide: Option<Arc<dyn HidHide>>,
    /// Takes the program's own HidHide lock around a read; none: the HidHide watch's.
    pub hidhide_lock: Option<HidHideExclusive>,
    /// The module files' owner; none: the one the Auto Mapping Tool writes through.
    pub store: Option<Arc<dyn ModuleStoreOwner>>,
    /// The Calibration window's backend; none: the one the program installed.
    pub calibration: Option<Arc<dyn CalibrationBackend>>,
    /// Curves `calibration.set` staged and `calibration.save` has not written: by (stick's row
    /// key, axis).
    staged: Mutex<BTreeMap<(String, u32), Curve>>,
}

impl Parts {
    /// The program's pieces (the module store, the calibration backend and the HidHide driver
    /// are looked up when a call runs).
    pub(crate) fn program(
        engine: Arc<Engine>,
        devices: Option<Arc<DeviceList>>,
        modules_dir: Option<PathBuf>,
        config: Arc<dyn ConfigOwner>,
        test_mode: bool,
    ) -> Self {
        Self {
            test_mode,
            engine,
            devices,
            modules_dir,
            config,
            hidhide: None,
            hidhide_lock: None,
            store: None,
            calibration: None,
            staged: Mutex::new(BTreeMap::new()),
        }
    }

    fn store(&self) -> Result<Arc<dyn ModuleStoreOwner>, CallError> {
        self.store
            .clone()
            .or_else(|| crate::mapper_wiring::claim_world().map(|w| Arc::clone(&w.store)))
            .ok_or_else(not_ready)
    }

    fn calibration(&self) -> Arc<dyn CalibrationBackend> {
        self.calibration
            .clone()
            .unwrap_or_else(gremlin_ui::calibration::backend)
    }

    fn hidhide(&self) -> Result<Arc<dyn HidHide>, CallError> {
        self.hidhide
            .clone()
            .or_else(|| crate::tester_wiring::program().map(|t| t.driver))
            .ok_or_else(not_ready)
    }

    /// The program's own HidHide lock (the watch's check lock); none before the program built it.
    fn hidhide_lock(&self) -> Option<HidHideExclusive> {
        self.hidhide_lock.clone().or_else(|| {
            crate::tester_wiring::program().map(|wiring| watch_lock(wiring.watch, HIDHIDE_WAIT))
        })
    }

    fn modules_dir(&self) -> Result<&Path, CallError> {
        self.modules_dir.as_deref().ok_or_else(not_ready)
    }
}

// --- registration ------------------------------------------------------------------------------

fn choices(names: &[&str]) -> Vec<Value> {
    names.iter().map(|n| json!(n)).collect()
}

fn device_arg(help: &str) -> Arg {
    Arg::new(ArgType::Str).required().help(help)
}

/// Registers the device calls (the shell calls this with the other calls, in the normal program
/// and in test mode; `ssm.test` only in test mode).
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        api.register(name, spec, Arc::new(move |args| work(&parts, args)));
    };
    add(
        "claims.list",
        CallSpec::new(
            "What the module files claim {device?, kind?, check?}: the inputs each stick passes on, the outputs with the vJoy driver's limits, Xbox (a pass-through, no claims) and, with check, whether one input is claimed and why.",
        )
        .reads()
        .arg("device", Arg::new(ArgType::Str).help("Only this device (name, folder or id)."))
        .arg(
            "kind",
            Arg::new(ArgType::Str)
                .help("input, output or all (default).")
                .choices(choices(&["input", "output", "all"])),
        )
        .arg(
            "check",
            Arg::new(ArgType::Object).help("{device, type: axis|button|hat|key, id}: is this input claimed?"),
        ),
        claims_list,
    );
    add(
        "module.set",
        CallSpec::new(
            "Changes a device's claim and names in its module file, as Module Setup's Save does (one History entry) {device, claims?, mode?, names?}.",
        )
        .main_thread()
        .arg("device", device_arg("The device's name, folder or id (modules.get lists them)."))
        .arg(
            "claims",
            Arg::new(ArgType::Object)
                .help("{axes?, buttons?, hats?, keys?}: lists of numbers; a kind left out stays as it is."),
        )
        .arg(
            "mode",
            Arg::new(ArgType::Str)
                .help("replace (default): these lists are the claim; add; remove.")
                .choices(choices(&["replace", "add", "remove"])),
        )
        .arg(
            "names",
            Arg::new(ArgType::Object)
                .help("{\"axis:1\": \"Roll\"}: a name for a claimed input; \"\" clears it."),
        ),
        module_set,
    );
    add(
        "calibration.get",
        CallSpec::new(
            "A connected stick's axes with their saved curve (low, centre, high), whether one is saved, and any curve staged by calibration.set {device, axis?}.",
        )
        .reads()
        .arg("device", device_arg("The stick's name, folder or id."))
        .arg("axis", Arg::new(ArgType::Int).min(1.0).help("Only this axis.")),
        calibration_get,
    );
    add(
        "calibration.set",
        CallSpec::new(
            "Stages one axis's curve {device, axis, low, high, center_low?, center_high?, with_center?, save?}; a curve the Calibration window would refuse is refused. save: true also writes it (one History entry).",
        )
        .main_thread()
        .arg("device", device_arg("The stick's name, folder or id."))
        .arg("axis", Arg::new(ArgType::Int).required().min(1.0).help("The axis number."))
        .arg("low", Arg::new(ArgType::Int).required().help("The lowest raw value."))
        .arg("high", Arg::new(ArgType::Int).required().help("The highest raw value."))
        .arg("center_low", Arg::new(ArgType::Int).help("The centre's low edge (default: halfway)."))
        .arg("center_high", Arg::new(ArgType::Int).help("The centre's high edge (default: halfway)."))
        .arg("with_center", Arg::new(ArgType::Bool).help("false: the curve has no centre (default true)."))
        .arg("save", Arg::new(ArgType::Bool).help("true: write it now.")),
        calibration_set,
    );
    add(
        "calibration.save",
        CallSpec::new(
            "Writes the staged curves of a stick in one save (one History entry) and applies them at once {device, axis?}.",
        )
        .main_thread()
        .arg("device", device_arg("The stick's name, folder or id."))
        .arg("axis", Arg::new(ArgType::Int).min(1.0).help("Only this axis (default: every staged one).")),
        calibration_save,
    );
    add(
        "hidhide.state",
        CallSpec::new(
            "What HidHide holds now and what the program saved {devices?}: the cloak, the list mode, the programs, the hidden devices; in_use when another program holds the driver. Read only.",
        )
        .reads()
        .arg(
            "devices",
            Arg::new(ArgType::Bool).help("true: also list the HID devices and whether each is hidden."),
        ),
        hidhide_state,
    );
    add(
        "devices.info",
        CallSpec::new(
            "The devices the program lists, as Device Information shows them {device?}: shown name, ids, axes, buttons, hats, vJoy number, twin name and notes.",
        )
        .main_thread()
        .reads()
        .arg("device", Arg::new(ArgType::Str).help("Only this device (name, shown name or id).")),
        devices_info,
    );
    add(
        "devices.rescan",
        CallSpec::new(
            "Reads the device list again at once, as the hot-plug update does after a device is plugged or unplugged {settle?}. Changes nothing on the PC.",
        )
        .arg(
            "settle",
            Arg::new(ArgType::Bool).help("true: also wait until the input thread has handled it."),
        ),
        devices_rescan,
    );
    add(
        "ssm.status",
        CallSpec::new(
            "Screen Saver Mode's status: the state, its settings, the test countdown, the hold, the Device Helper and how many devices are still switched off.",
        )
        .reads(),
        ssm_status,
    );
    if parts.test_mode {
        add(
            "ssm.test",
            CallSpec::new(
                "Test mode: Screen Saver Mode's test {action, seconds?, tick?}: start (a countdown), cancel, or now (turn displays off now).",
            )
            .arg(
                "action",
                Arg::new(ArgType::Str)
                    .required()
                    .help("start, cancel or now.")
                    .choices(choices(&["start", "cancel", "now"])),
            )
            .arg(
                "seconds",
                Arg::new(ArgType::Float).min(0.0).max(3600.0).help("The countdown for start (5 if not given)."),
            )
            .arg(
                "tick",
                Arg::new(ArgType::Bool).help("true: run one tick of the mode's timer afterwards."),
            ),
            ssm_test,
        );
    }
}

// --- the shapes ---------------------------------------------------------------------------------

fn list_json(set: &BTreeSet<u32>) -> Value {
    json!(set.iter().copied().collect::<Vec<u32>>())
}

fn claim_json(claim: &Claim) -> Value {
    json!({
        "axes": list_json(&claim.axes),
        "buttons": list_json(&claim.buttons),
        "hats": list_json(&claim.hats),
        "keys": claim.keys.len(),
        "all_keys": claim.keys.is_empty() && !claim.keys_chosen,
    })
}

fn curve_json(curve: &Curve) -> Value {
    json!({
        "low": curve.low,
        "center_low": curve.center_low,
        "center_high": curve.center_high,
        "high": curve.high,
        "with_center": curve.with_center,
    })
}

fn damaged_text(path: &Path, reason: &str) -> String {
    format!(
        "The module file {} is damaged ({reason}), so nothing was changed. Restore or fix the file first.",
        path.display()
    )
}

/// The module file for `asked`; a damaged file is `refused`, none is `not_found`.
fn find_module(dir: &Path, asked: &str) -> Result<Module, CallError> {
    let want = asked.trim().to_lowercase();
    if want.is_empty() {
        return Err(bad_args("device is the device's name, folder or id."));
    }
    if let Some(m) = read_modules(dir)
        .into_iter()
        .find(|m| matches_module(m, &want))
    {
        return Ok(m);
    }
    if let Some((_, file, reason)) = damaged_modules(dir)
        .into_iter()
        .find(|(slug, ..)| slug.to_lowercase() == want)
    {
        return Err(CallError::new(damaged_text(&file, &reason), Code::Refused));
    }
    Err(CallError::new(
        format!("There's no module file for '{asked}'."),
        Code::NotFound,
    ))
}

// --- claims.list --------------------------------------------------------------------------------

fn kind_of(name: &str) -> Option<Kind> {
    match name {
        "axis" => Some(Kind::Axis),
        "button" => Some(Kind::Button),
        "hat" => Some(Kind::Hat),
        "key" => Some(Kind::Key),
        _ => None,
    }
}

fn claims_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let dir = p.modules_dir()?;
    let which = match str_arg(args, "kind") {
        "" => "all",
        other => other,
    };
    let want = str_arg(args, "device").trim().to_lowercase();
    let context = p.engine.device_context();
    let plugged = |guid: &str| {
        !guid.is_empty()
            && context
                .sticks
                .iter()
                .any(|s| guid_key(&s.guid) == guid_key(guid))
    };
    let modules = read_modules(dir);
    let listed = |m: &&Module| want.is_empty() || matches_module(m, &want);
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut xbox = Vec::new();
    for m in modules.iter().filter(listed) {
        if is_gremlin_xbox_name(&m.name) {
            xbox.push(json!({
                "device": m.name,
                "slug": m.slug,
                "claims": Value::Null,
                "note": "pass-through to ViGEm: an Xbox pad has no claims",
            }));
        } else if m.is_output() {
            let limits = crate::mapper_wiring::claim_world()
                .and_then(|w| w.vjoy_limits(gremlin_core::modules::vjoy_id_from_name(&m.name)));
            outputs.push(json!({
                "vjoy": gremlin_core::modules::vjoy_id_from_name(&m.name),
                "device": m.name,
                "slug": m.slug,
                "claims": claim_json(&m.claim),
                "names": m.claim.friendly,
                "driver_limits": limits.map_or(Value::Null, |l| json!({
                    "axes": list_json(&l.axes),
                    "buttons": list_json(&l.buttons),
                    "hats": list_json(&l.hats),
                })),
            }));
        } else {
            inputs.push(json!({
                "device": m.name,
                "slug": m.slug,
                "guid": m.bound_guid,
                "plugged": plugged(&m.bound_guid),
                "claims": claim_json(&m.claim),
                "names": m.claim.friendly,
            }));
        }
    }
    let damaged: Vec<Value> = damaged_modules(dir)
        .into_iter()
        .filter(|(slug, ..)| want.is_empty() || slug.to_lowercase() == want)
        .map(|(slug, file, reason)| {
            json!({"slug": slug, "path": file.display().to_string(), "damaged": reason})
        })
        .collect();
    if !want.is_empty()
        && inputs.is_empty()
        && outputs.is_empty()
        && xbox.is_empty()
        && damaged.is_empty()
    {
        return Err(CallError::new(
            format!(
                "There's no module file for '{}'.",
                str_arg(args, "device").trim()
            ),
            Code::NotFound,
        ));
    }
    let mut reply = Map::new();
    if which != "output" {
        reply.insert("inputs".into(), json!(inputs));
    }
    if which != "input" {
        reply.insert("outputs".into(), json!(outputs));
        reply.insert("xbox".into(), json!(xbox));
    }
    reply.insert("damaged".into(), json!(damaged));
    if let Some(check) = args.get("check") {
        reply.insert("check".into(), claim_check(&modules, check)?);
    }
    Ok(Value::Object(reply))
}

/// `check`: is one input claimed, and by what.
fn claim_check(modules: &[Module], check: &Value) -> Result<Value, CallError> {
    let object = check
        .as_object()
        .ok_or_else(|| bad_args("check is {device, type, id}."))?;
    let asked = str_arg(object, "device").trim().to_lowercase();
    let kind = kind_of(str_arg(object, "type"))
        .ok_or_else(|| bad_args("check.type is axis, button, hat or key."))?;
    let id = object
        .get("id")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| bad_args("check.id is a number."))?;
    let module = modules
        .iter()
        .find(|m| !asked.is_empty() && matches_module(m, &asked))
        .ok_or_else(|| {
            CallError::new(
                format!("There's no module file for '{asked}'."),
                Code::NotFound,
            )
        })?;
    let claim = &module.claim;
    let (claimed, by, reason) = if claim.allows(kind, id) {
        (true, "file", "the module file lists it".to_owned())
    } else if kind == Kind::Key && claim.keys.is_empty() && !claim.keys_chosen {
        (
            true,
            "keys_chosen",
            "no keys are chosen, so every key passes".to_owned(),
        )
    } else {
        (
            false,
            "not claimed",
            format!(
                "the module file of {} doesn't list {} {id}, so the program reads it as neutral",
                module.name,
                kind.name()
            ),
        )
    };
    Ok(json!({
        "device": module.name,
        "type": kind.name(),
        "id": id,
        "claimed": claimed,
        "by": by,
        "reason": reason,
    }))
}

// --- module.set ---------------------------------------------------------------------------------

/// `store.edit_temp_dir`'s folder name for an id key (":" can't be in one).
fn key_dir(key: &str) -> String {
    let text = key.replace(':', "_");
    let text = text.trim();
    let text = if text.is_empty() { "device" } else { text };
    text.chars().take(80).collect()
}

/// Module Setup holds an edit of this device (its `state.json` is in the edit's folder).
fn setup_edit_open(dir: &Path, module: &Module) -> bool {
    let base = dir.join("cache").join("edit-setup");
    if module.folder_id.is_empty() {
        // No id to name the edit by: any open Module Setup edit may be this device's.
        return std::fs::read_dir(&base).is_ok_and(|entries| {
            entries
                .filter_map(|e| e.ok())
                .any(|e| e.path().join("state.json").is_file())
        });
    }
    base.join(key_dir(&module.folder_id))
        .join("state.json")
        .is_file()
}

/// A list of positive whole numbers from the request, `None` when the kind was left out.
fn id_list(claims: &Map<String, Value>, name: &str) -> Result<Option<Vec<u32>>, CallError> {
    let Some(raw) = claims.get(name) else {
        return Ok(None);
    };
    let list = raw
        .as_array()
        .ok_or_else(|| bad_args(format!("claims.{name} is a list of numbers.")))?;
    let mut ids: Vec<u32> = Vec::new();
    for item in list {
        let id = item
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n >= 1)
            .ok_or_else(|| bad_args(format!("claims.{name}: {item} is not a number from 1.")))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(Some(ids))
}

/// The claim of one kind after the change.
fn combine(mode: &str, current: &[u32], given: Option<Vec<u32>>) -> Vec<u32> {
    let Some(given) = given else {
        return current.to_vec();
    };
    match mode {
        "add" => {
            let mut all = current.to_vec();
            all.extend(given.into_iter().filter(|id| !current.contains(id)));
            all
        }
        "remove" => current
            .iter()
            .copied()
            .filter(|id| !given.contains(id))
            .collect(),
        _ => given,
    }
}

/// The first requested input the vJoy driver doesn't give the device, as a sentence.
fn beyond_driver(
    limits: &Limits,
    axes: &Option<Vec<u32>>,
    buttons: &Option<Vec<u32>>,
    hats: &Option<Vec<u32>>,
) -> Option<String> {
    let find = |ids: &Option<Vec<u32>>, allowed: &BTreeSet<u32>| {
        ids.iter()
            .flatten()
            .copied()
            .find(|id| !allowed.contains(id))
    };
    if let Some(id) = find(axes, &limits.axes) {
        return Some(format!("The vJoy driver gives this device no axis {id}."));
    }
    if let Some(id) = find(buttons, &limits.buttons) {
        return Some(format!("The vJoy driver gives this device no button {id}."));
    }
    find(hats, &limits.hats).map(|id| format!("The vJoy driver gives this device no hat {id}."))
}

fn module_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let dir = p.modules_dir()?;
    let store = p.store()?;
    let module = find_module(dir, str_arg(args, "device"))?;
    if is_gremlin_xbox_name(&module.name) {
        return Err(CallError::new(
            "An Xbox pad's module passes everything on to ViGEm and has no claims, so there's nothing to set.",
            Code::Refused,
        ));
    }
    let path = module.dir.join(MODULE_FILE);
    if setup_edit_open(dir, &module) {
        return Err(CallError::new(
            "Module Setup is open for this device with an edit in progress. Save or cancel it there first.",
            Code::Busy,
        ));
    }
    let mode = match str_arg(args, "mode") {
        "" => "replace",
        other => other,
    };
    let empty = Map::new();
    let claims = match args.get("claims") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => return Err(bad_args("claims is {axes?, buttons?, hats?, keys?}.")),
    };
    let names = match args.get("names") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => return Err(bad_args("names is {\"axis:1\": \"Roll\", ...}.")),
    };
    if claims.is_empty() && names.is_empty() {
        return Err(bad_args("Give claims, names or both."));
    }
    for key in claims.keys() {
        if !["axes", "buttons", "hats", "keys"].contains(&key.as_str()) {
            return Err(bad_args(format!(
                "claims.{key}: the kinds are axes, buttons, hats and keys."
            )));
        }
    }
    let given_axes = id_list(claims, "axes")?;
    let given_buttons = id_list(claims, "buttons")?;
    let given_hats = id_list(claims, "hats")?;
    let given_keys = id_list(claims, "keys")?;
    // An input the connected stick doesn't have can't be claimed (03 S151).
    let context = p.engine.device_context();
    let gk = guid_key(&module.bound_guid);
    if !module.is_output() && !gk.is_empty() {
        let missing = context
            .axis_ids
            .get(&gk)
            .and_then(|ids| given_axes.iter().flatten().find(|a| !ids.contains(a)));
        if let Some(bad) = missing {
            return Err(bad_args(format!("The device has no axis {bad}.")));
        }
        if let Some(&(buttons, _, hats)) = context.counts.get(&gk) {
            let over = |ids: &Option<Vec<u32>>, count: usize| {
                ids.iter()
                    .flatten()
                    .copied()
                    .find(|id| !usize::try_from(*id).is_ok_and(|n| n <= count))
            };
            if let Some(bad) = over(&given_buttons, buttons) {
                return Err(bad_args(format!("The device has no button {bad}.")));
            }
            if let Some(bad) = over(&given_hats, hats) {
                return Err(bad_args(format!("The device has no hat {bad}.")));
            }
        }
    }
    // A vJoy device can't be claimed past what the driver gives it (what claims.list shows as
    // driver_limits); removing is always allowed.
    if module.is_output() && mode != "remove" {
        let limits = crate::mapper_wiring::claim_world()
            .and_then(|w| w.vjoy_limits(gremlin_core::modules::vjoy_id_from_name(&module.name)));
        if let Some(why) =
            limits.and_then(|l| beyond_driver(&l, &given_axes, &given_buttons, &given_hats))
        {
            return Err(bad_args(why));
        }
    }
    let sorted = |set: &BTreeSet<u32>| set.iter().copied().collect::<Vec<u32>>();
    let axes = combine(mode, &sorted(&module.claim.axes), given_axes);
    let buttons = combine(mode, &sorted(&module.claim.buttons), given_buttons);
    let hats = combine(mode, &sorted(&module.claim.hats), given_hats);
    let keys = combine(mode, &module.claim.keys, given_keys);
    let sort = |mut ids: Vec<u32>| {
        ids.sort_unstable();
        ids
    };
    let (axes, buttons, hats) = (sort(axes), sort(buttons), sort(hats));
    let claimed_keys: BTreeSet<String> = axes
        .iter()
        .map(|id| format!("axis:{id}"))
        .chain(buttons.iter().map(|id| format!("button:{id}")))
        .chain(hats.iter().map(|id| format!("hat:{id}")))
        .chain(keys.iter().map(|id| format!("key:{id}")))
        .collect();
    let mut edited: Vec<(String, String)> = Vec::new();
    for (key, text) in names {
        let text = text
            .as_str()
            .ok_or_else(|| bad_args(format!("names.{key} is text (\"\" clears the name).")))?;
        if !claimed_keys.contains(key) {
            return Err(bad_args(format!(
                "names.{key}: that input isn't claimed (names are \"axis:1\", \"button:3\", \"hat:1\" or \"key:N\")."
            )));
        }
        edited.push((key.clone(), text.trim().to_owned()));
    }
    let ids = |list: &[u32]| list.iter().map(|id| i64::from(*id)).collect::<Vec<i64>>();
    let input = SaveInput {
        buttons: ids(&buttons),
        axes: ids(&axes),
        hats: ids(&hats),
        keys: ids(&keys),
        edited,
        claimed_keys,
    };
    let connected = !gk.is_empty() && context.sticks.iter().any(|s| guid_key(&s.guid) == gk);
    let params = SaveParams {
        name: module.name.clone(),
        direction: String::new(),
        guid: module.bound_guid.clone(),
        connected,
        keyboard: module.name.trim().eq_ignore_ascii_case("keyboard"),
        photo: String::new(),
        remove_image: false,
    };
    let mut change = |doc: &mut Doc| -> bool {
        apply_claim(doc, &input, &params, &mut |_, _| {}, &|_| String::new());
        true
    };
    let done = made_by("api", || store.update_path(&path, &mut change, WHO, true));
    match done {
        Ok(true) => {}
        Ok(false) => {
            let reason = gremlin_core::module_file_io::damage_reason(&path);
            return Err(if reason.is_empty() {
                CallError::failed("Nothing was written.")
            } else {
                CallError::new(damaged_text(&path, &reason), Code::Refused)
            });
        }
        Err(error) => return Err(CallError::failed(error.to_string())),
    }
    let written = store.read_path(&path);
    let written_value = Value::Object(written.clone());
    if let Some(field) = claim_mismatch(&written_value, &input) {
        return Err(CallError::failed(format!(
            "The module file was written, but its {field} read back different from what was set."
        )));
    }
    let claim = Claim::read(&written);
    Ok(json!({
        "device": module.name,
        "path": path.display().to_string(),
        "written": true,
        "claims": claim_json(&claim),
        "names": claim.friendly,
        "history": "recorded",
        "mismatch": Value::Null,
    }))
}

// --- calibration ----------------------------------------------------------------------------------

/// The connected stick with an input module that `asked` names.
fn find_stick(backend: &dyn CalibrationBackend, asked: &str) -> Result<ModuleRow, CallError> {
    let want = asked.trim().to_lowercase();
    if want.is_empty() {
        return Err(bad_args("device is the stick's name, folder or id."));
    }
    backend
        .modules()
        .into_iter()
        .find(|row| {
            [&row.key, &row.slug, &row.name]
                .iter()
                .any(|n| n.to_lowercase() == want)
                || (!row.guid.is_empty() && guid_key(&row.guid) == guid_key(&want))
        })
        .ok_or_else(|| {
            CallError::new(
                format!("There's no connected stick '{asked}' with an input module to calibrate."),
                Code::NotFound,
            )
        })
}

fn axis_arg(args: &Map<String, Value>) -> Result<Option<u32>, CallError> {
    match args.get("axis") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n >= 1)
            .map(Some)
            .ok_or_else(|| bad_args("axis is a number from 1.")),
    }
}

fn calibration_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let backend = p.calibration();
    let row = find_stick(&*backend, str_arg(args, "device"))?;
    let only = axis_arg(args)?;
    let info = backend.open(&row.slug).ok_or_else(|| {
        CallError::new(
            format!("The stick '{}' isn't connected.", row.name),
            Code::NotFound,
        )
    })?;
    let claimed = backend.claimed_axes(&row.slug);
    // The saved curve says the default for "not saved" too: the file's own list tells.
    let saved: Option<BTreeSet<u32>> = p.modules_dir.as_ref().and_then(|dir| {
        read_modules(dir)
            .into_iter()
            .find(|m| m.slug == row.slug)
            .map(|m| m.calibration.keys().copied().collect())
    });
    let staged = lock(&p.staged);
    let mut axes = Vec::new();
    for axis in &info.axes {
        if only.is_some_and(|a| a != axis.axis_id) {
            continue;
        }
        let curve = backend.saved_curve(&row.slug, &info.guid, axis.axis_id);
        let mut entry = json!({
            "axis": axis.axis_id,
            "label": axis.label,
            "claimed": claimed.as_ref().is_none_or(|c| c.contains(&axis.axis_id)),
            "saved": saved.as_ref().map_or(Value::Null, |s| json!(s.contains(&axis.axis_id))),
            "curve": curve_json(&curve),
        });
        if let Some(curve) = staged.get(&(row.key.clone(), axis.axis_id)) {
            entry["staged"] = curve_json(curve);
        }
        axes.push(entry);
    }
    if let Some(a) = only.filter(|_| axes.is_empty()) {
        return Err(bad_args(format!("The stick has no axis {a}.")));
    }
    Ok(json!({
        "device": row.name,
        "slug": row.slug,
        "guid": info.guid,
        "path": row.path,
        "plugged": true,
        "axes": axes,
    }))
}

fn curve_value(args: &Map<String, Value>, name: &str) -> Result<Option<i64>, CallError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .filter(|n| (CURVE_MIN..=CURVE_MAX).contains(n))
            .map(Some)
            .ok_or_else(|| bad_args(format!("{name} is a whole number within 32 bits."))),
    }
}

fn calibration_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let backend = p.calibration();
    let row = find_stick(&*backend, str_arg(args, "device"))?;
    let axis = axis_arg(args)?.ok_or_else(|| bad_args("axis is needed."))?;
    let info = backend.open(&row.slug).ok_or_else(|| {
        CallError::new(
            format!("The stick '{}' isn't connected.", row.name),
            Code::NotFound,
        )
    })?;
    if !info.axes.iter().any(|a| a.axis_id == axis) {
        return Err(bad_args(format!("The stick has no axis {axis}.")));
    }
    let low = curve_value(args, "low")?.ok_or_else(|| bad_args("low is needed."))?;
    let high = curve_value(args, "high")?.ok_or_else(|| bad_args("high is needed."))?;
    let middle = (low + high) / 2;
    let curve = Curve {
        low,
        center_low: curve_value(args, "center_low")?.unwrap_or(middle),
        center_high: curve_value(args, "center_high")?.unwrap_or(middle),
        high,
        with_center: args
            .get("with_center")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    };
    let problem = refused_reason(&curve);
    if !problem.is_empty() {
        return Err(CallError::new(problem, Code::Refused));
    }
    lock(&p.staged).insert((row.key.clone(), axis), curve);
    let mut reply = json!({
        "device": row.name,
        "axis": axis,
        "staged": curve_json(&curve),
        "saved": false,
    });
    if args.get("save").and_then(Value::as_bool) == Some(true) {
        let saved = save_staged(p, &*backend, &row, &info.guid, Some(axis))?;
        reply["saved"] = json!(true);
        reply["history"] = saved["history"].clone();
    }
    Ok(reply)
}

fn calibration_save(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let backend = p.calibration();
    let row = find_stick(&*backend, str_arg(args, "device"))?;
    let only = axis_arg(args)?;
    let guid = backend
        .open(&row.slug)
        .map_or_else(|| row.guid.clone(), |info| info.guid);
    save_staged(p, &*backend, &row, &guid, only)
}

/// The staged curves of one stick written in one save, then applied at once.
fn save_staged(
    p: &Parts,
    backend: &dyn CalibrationBackend,
    row: &ModuleRow,
    guid: &str,
    only: Option<u32>,
) -> Result<Value, CallError> {
    let write: Vec<(u32, Curve)> = lock(&p.staged)
        .iter()
        .filter(|((key, axis), _)| *key == row.key && only.is_none_or(|a| a == *axis))
        .map(|((_, axis), curve)| (*axis, *curve))
        .collect();
    if write.is_empty() {
        return Err(bad_args(
            "Nothing is staged for this stick. Stage a curve with calibration.set first.",
        ));
    }
    if !made_by("api", || backend.write_axes(&row.slug, &write)) {
        return Err(CallError::failed(
            "Nothing was saved: the stick's module file is damaged or couldn't be written.",
        ));
    }
    {
        let mut staged = lock(&p.staged);
        for (axis, _) in &write {
            staged.remove(&(row.key.clone(), *axis));
        }
    }
    for (axis, _) in &write {
        backend.reload_calibration(guid, *axis);
    }
    Ok(json!({
        "device": row.name,
        "saved": write.iter().map(|(axis, _)| *axis).collect::<Vec<u32>>(),
        "history": "recorded",
    }))
}

// --- hidhide.state --------------------------------------------------------------------------------

/// A saved HidHide setting as the program reads it: its text, "" when it has none. A setting
/// the settings owner can't read is "" too, and why is added to `errors` (`settings_error`).
fn saved_text(config: &dyn ConfigOwner, name: &str, errors: &mut Vec<String>) -> String {
    if !config.exists("display", "hidhide", name) {
        return String::new();
    }
    match config.value("display", "hidhide", name) {
        Ok(gremlin_core::config::Value::Text(t) | gremlin_core::config::Value::Path(t)) => {
            t.trim().to_owned()
        }
        Ok(gremlin_core::config::Value::Int(i)) if i != 0 => i.to_string(),
        Ok(gremlin_core::config::Value::Bool(true)) => "True".to_owned(),
        Ok(_) => String::new(),
        Err(error) => {
            errors.push(format!("{name}: {error}"));
            String::new()
        }
    }
}

/// A saved list setting (a JSON list in text); text that isn't a list is added to `errors`.
fn saved_list(text: &str, name: &str, errors: &mut Vec<String>) -> Option<Vec<Value>> {
    if text.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => Some(items),
        _ => {
            errors.push(format!("{name}: the saved text isn't a list."));
            None
        }
    }
}

/// `hidhide.state` as the call answers it without `devices`, over `driver` (the program's own)
/// inside `watch`'s check lock and the saved setup in `config` (Save Diagnostics' Running now,
/// 01 S254). Any thread: it waits for a check of the watch only [`RUNNING_NOW_WAIT`], then
/// gives [`RUNNING_NOW_BUSY`] (the call itself waits 2 s).
pub(crate) fn hidhide_now(
    engine: Arc<Engine>,
    config: Arc<dyn ConfigOwner>,
    test_mode: bool,
    driver: Arc<dyn HidHide>,
    watch: &HidHideWatch,
) -> Result<Value, String> {
    let mut parts = Parts::program(engine, None, None, config, test_mode);
    parts.hidhide = Some(driver);
    parts.hidhide_lock = Some(watch_lock(watch.clone(), RUNNING_NOW_WAIT));
    hidhide_state(&parts, &Map::new()).map_err(|error| match error.code {
        Code::Busy => RUNNING_NOW_BUSY.to_owned(),
        _ => error.text,
    })
}

fn hidhide_state(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let driver = p.hidhide()?;
    // One open for all four settings (the driver allows one opener at a time), taken while the
    // program's own HidHide check is not using the driver.
    let mut read = None;
    let mut look = || read = Some((driver.read_state(), driver.last_open_error()));
    let ran = match p.hidhide_lock() {
        Some(exclusive) => exclusive(&mut look),
        None => {
            look();
            true
        }
    };
    let Some((state, open_error)) = read.filter(|_| ran) else {
        return Err(CallError::new(
            "The program's own HidHide check is using the driver. Try again in a moment.",
            Code::Busy,
        ));
    };
    let in_use = state.is_none() && open_error == ERROR_ACCESS_DENIED;
    let installed = if state.is_some() || in_use {
        json!(true)
    } else if open_error == ERROR_FILE_NOT_FOUND {
        json!(false)
    } else {
        Value::Null
    };
    let config: &dyn ConfigOwner = &*p.config;
    let mut errors: Vec<String> = Vec::new();
    let saved_cloak = match saved_text(config, "cloak", &mut errors)
        .to_lowercase()
        .as_str()
    {
        "on" => json!(true),
        "off" => json!(false),
        _ => Value::Null,
    };
    let saved_mode = match saved_text(config, "list-mode", &mut errors)
        .to_lowercase()
        .as_str()
    {
        "block" => json!("block"),
        "allow" => json!("allow"),
        _ => Value::Null,
    };
    let hidden_text = saved_text(config, "hidden-devices", &mut errors);
    let saved_hidden =
        saved_list(&hidden_text, "hidden-devices", &mut errors).map_or(Value::Null, |items| {
            json!(items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_owned))
                .filter(|t| !t.trim().is_empty())
                .collect::<Vec<String>>())
        });
    let games_text = saved_text(config, "games", &mut errors);
    let saved_programs: Vec<Value> = saved_list(&games_text, "games", &mut errors)
        .unwrap_or_default()
        .iter()
        .map(|row| {
            json!({
                "name": row.get("name").and_then(Value::as_str).unwrap_or_default(),
                "path": row.get("path").and_then(Value::as_str).unwrap_or_else(|| row.as_str().unwrap_or_default()),
            })
        })
        .collect();
    let managed = saved_text(config, "managed", &mut errors).to_lowercase() == "yes";
    let start = config.exists("global", "general", "hidhide-on-start")
        && matches!(
            config.value("global", "general", "hidhide-on-start"),
            Ok(gremlin_core::config::Value::Bool(true))
        );
    let read = |f: &dyn Fn(&gremlin_drivers::hidhide::HidHideState) -> Option<Value>| {
        state.as_ref().and_then(f).unwrap_or(Value::Null)
    };
    let mut reply = json!({
        "installed": installed,
        "in_use": in_use,
        "version": driver.driver_version(),
        "cloak": {"driver": read(&|s| s.cloak.map(|c| json!(c))), "saved": saved_cloak},
        "mode": {
            "driver": read(&|s| s.inverse.map(|i| json!(if i { "block" } else { "allow" }))),
            "saved": saved_mode,
        },
        "controls_hidhide": managed,
        "start_automatically": start,
        "programs": {
            "driver": read(&|s| s.apps.as_ref().map(|a| json!(a))),
            "saved": saved_programs,
        },
        "hidden": {
            "driver": read(&|s| s.devices.as_ref().map(|d| json!(d))),
            "saved": saved_hidden,
        },
        "last_error": driver.last_error(),
        "settings_error": if errors.is_empty() { Value::Null } else { json!(errors.join("; ")) },
        "test_mode_fake": p.test_mode,
    });
    if args.get("devices").and_then(Value::as_bool) == Some(true) {
        let hidden: Vec<String> = state
            .as_ref()
            .and_then(|s| s.devices.clone())
            .unwrap_or_default()
            .iter()
            .map(|d| d.to_uppercase())
            .collect();
        let rows: Vec<Value> = driver
            .list_hid_devices(false)
            .into_iter()
            .map(|d| {
                let is_hidden = d
                    .instance_ids
                    .iter()
                    .chain(std::iter::once(&d.instance_id))
                    .any(|id| hidden.contains(&id.to_uppercase()));
                json!({"name": d.name, "instance_id": d.instance_id, "hidden": is_hidden})
            })
            .collect();
        reply["hid_devices"] = json!(rows);
    }
    Ok(reply)
}

// --- devices.info, devices.rescan -----------------------------------------------------------------

fn devices_info(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let list = p.devices.as_ref().ok_or_else(not_ready)?;
    let asked = str_arg(args, "device").trim();
    let want = asked.to_lowercase();
    let twins = list.stored_twins();
    let mut rows = Vec::new();
    for (device, note) in list.information_devices() {
        let shown = list.shown_name(&device.guid);
        if !want.is_empty()
            && ![&device.name, &shown]
                .iter()
                .any(|n| n.to_lowercase() == want)
            && guid_key(&device.guid) != guid_key(&want)
        {
            continue;
        }
        let virtual_ = device.is_virtual();
        rows.push(json!({
            "name": device.name,
            "shown_name": if shown.is_empty() { device.name.clone() } else { shown },
            "guid": device.guid,
            "vid": format!("{:04X}", device.vendor_id),
            "pid": format!("{:04X}", device.product_id),
            "axes": device.axes.len(),
            "axis_ids": device.axes,
            "buttons": device.button_count,
            "hats": device.hat_count,
            // The device list does not keep the driver's index.
            "joystick_id": Value::Null,
            "virtual": virtual_,
            "vjoy_id": if virtual_ && device.vjoy_id > 0 { json!(device.vjoy_id) } else { Value::Null },
            "twin_name": twins.get(&device.guid).map_or(Value::Null, |t| json!(t)),
            "note": note,
            "left_out": note == NOTE_LEFT_OUT,
            "own_pad": note == NOTE_OWN_PAD,
            "plugged": true,
        }));
    }
    if !want.is_empty() && rows.is_empty() {
        return Err(CallError::new(
            format!("There's no device '{asked}' in the device list."),
            Code::NotFound,
        ));
    }
    Ok(json!({"devices": rows}))
}

fn devices_rescan(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let found = p.engine.rescan_devices()?;
    let in_after: BTreeSet<&String> = found.after.iter().map(|(guid, _)| guid).collect();
    let in_before: BTreeSet<&String> = found.before.iter().map(|(guid, _)| guid).collect();
    let names = |rows: &[(String, String)], not_in: &BTreeSet<&String>| -> Vec<String> {
        rows.iter()
            .filter(|(guid, _)| !not_in.contains(guid))
            .map(|(_, name)| name.clone())
            .collect()
    };
    let settled = if args.get("settle").and_then(Value::as_bool) == Some(true) {
        json!(p.engine.settle_input(Duration::from_secs(2)))
    } else {
        Value::Null
    };
    Ok(json!({
        "before": found.before.len(),
        "after": found.after.len(),
        "plugged": names(&found.after, &in_before),
        "unplugged": names(&found.before, &in_after),
        "layout_changed": found.layout_changed.iter().collect::<Vec<_>>(),
        "settled": settled,
    }))
}

// --- Screen Saver Mode ------------------------------------------------------------------------------

fn ssm_settings_json(s: &SsmSettings) -> Value {
    json!({
        "enabled": s.enabled,
        "screen_saver_on": s.screen_saver_on,
        "screen_saver_wait_s": s.screen_saver_wait_s,
        "power_off_on": s.power_off_on,
        "power_off_wait_s": s.power_off_wait_s,
        "hold_fullscreen": s.hold_fullscreen,
        "hold_controller": s.hold_controller,
        "controller_movement_pct": s.controller_movement_pct,
        "controller_hold_s": s.controller_hold_s,
        "devices_wait_s": s.devices_wait_s,
    })
}

fn ssm_status_json(engine: &Engine) -> Value {
    let ssm = engine.screen_saver();
    let mode = ssm.mode();
    let (reason, subject) = mode.hold_now();
    json!({
        "status": ssm.state(),
        "settings": ssm_settings_json(&mode.settings()),
        "running": mode.running(),
        "test_remaining_s": mode.test_remaining(),
        "hold": {"reason": reason, "subject": subject},
        // The elevated Device Helper that switches devices off and on, and the devices the
        // journal lists as not enabled yet (left off, or waiting to be switched back on).
        "helper": {
            "running": ssm.disabler().helper_running(),
            "problem": ssm.disabler().status_text(),
        },
        "devices": {"pending_off": ssm.disabler().journal().not_enabled().len()},
        "layer": if ssm.fakes().is_some() { "fake" } else { "real" },
    })
}

fn ssm_status(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    Ok(ssm_status_json(&p.engine))
}

fn ssm_test(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    if !p.test_mode || !p.engine.test_mode() {
        return Err(CallError::new(
            "Screen Saver Mode's test switches the real displays off; it runs in test mode only.",
            Code::Refused,
        ));
    }
    let mode = p.engine.screen_saver().mode();
    let action = str_arg(args, "action");
    if !["start", "cancel", "now"].contains(&action) {
        return Err(bad_args("action is start, cancel or now."));
    }
    if action != "cancel" && !mode.running() {
        return Err(CallError::new(
            "Screen Saver Mode is off. Switch it on first: window.open tools.screenSaverMode, then window.click \"Screen Saver Mode\" ssmEnabled (its switch is not an Options setting, so option.set cannot reach it).",
            Code::Refused,
        ));
    }
    match action {
        "start" => mode.start_test(
            args.get("seconds")
                .and_then(Value::as_f64)
                .unwrap_or(TEST_SECONDS),
        ),
        "cancel" => mode.cancel_test(),
        _ => mode.turn_off_now(),
    }
    if args.get("tick").and_then(Value::as_bool) == Some(true) {
        mode.tick();
    }
    let mut reply = ssm_status_json(&p.engine);
    reply["action"] = json!(action);
    reply["started"] = json!(action == "start" && mode.test_remaining() > 0);
    Ok(reply)
}

#[cfg(test)]
mod tests;
