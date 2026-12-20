// SPDX-License-Identifier: GPL-3.0-only

//! The control API's information calls (control API batch 1, `claude/plans/2026-12-19-control-api`
//! CONTRACT-1, study-data 3.5-3.9; spec page 13): `health.list`, `history.list`,
//! `history.restore`, `search.query`, `library.list`, `library.get`, `library.apply`,
//! `modules.get`, `settings.get`, `settings.flush`, `drivers.status`, `osc.recent` and, in test
//! mode only, `osc.send`.
//!
//! Every call reads or changes through the owner that already has the job (Health's results,
//! History, the Search backend, the Device Library backend, the module reader, the settings
//! owner, the Drivers backend, OSC's traffic log and sender); this file only shapes the JSON.
//! The owners sit behind small ports ([`HealthPort`] ...) so the tests use fakes; the real ones
//! are in `real.rs`, and [`Parts::program`] builds them.
//!
//! Safety classes: all reads are plain. `history.restore` refuses an entry that touches the
//! "Allow control from other programs" setting (only the user changes it), refuses a restore
//! into the open profile while a Run is going, and refuses one that would replace unsaved work
//! unless `discard: true`. `library.apply` needs `confirm: true`. `osc.send` is registered in
//! test mode only. Calls that open the profile or the Library run on the main thread.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::config::Value as Setting;
use gremlin_core::control::{
    Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler, LONG_TIMEOUT,
};
use gremlin_core::history::{Entry, RestoreResult, AREAS};
use gremlin_core::output::OscRequest;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::search_query::Labels;
use gremlin_helper::drivers::{self as hd, VJoyDevice};
use gremlin_ui::search_window::{IndexStatus, WindowRow};
use serde_json::{json, Map, Value};

mod data;
mod library;
mod real;
#[cfg(test)]
mod tests;

// --- the ports ---------------------------------------------------------------------------------

/// One finding of a Health row.
pub(crate) struct HealthCheck {
    pub check: String,
    pub why: String,
}

/// One binding of the open profile with its findings.
pub(crate) struct HealthRow {
    /// Where the binding is: device, mode, input, action.
    pub binding: Value,
    pub checks: Vec<HealthCheck>,
}

/// Health's results over the open profile, and the plugins' notices.
pub(crate) trait HealthPort: Send + Sync {
    /// The rows with a finding; `not_ready` while Search is still reading.
    fn rows(&self) -> Result<Vec<HealthRow>, CallError>;
    /// The plugin notices now (each `{id, plugin, level, text}`).
    fn notices(&self) -> Vec<Value>;
}

/// What History says of an entry.
pub(crate) struct EntryFacts {
    pub when: String,
    pub can_restore_before: bool,
    pub can_restore_after: bool,
    pub danger: bool,
}

/// History.
pub(crate) trait HistoryPort: Send + Sync {
    /// The entries, newest first; `area` filters.
    fn entries(&self, area: Option<&str>) -> Vec<Entry>;
    fn entry(&self, id: &str) -> Option<Entry>;
    fn describe(&self, entry: &Entry) -> EntryFacts;
    fn restore(&self, id: &str, which: &str, outside_ok: bool) -> RestoreResult;
}

/// What the open profile is doing.
pub(crate) trait EditState: Send + Sync {
    /// The open profile has unsaved changes.
    fn unsaved(&self) -> bool;
    /// A Run is going.
    fn run_active(&self) -> bool;
    /// The main window is up (`Main.qml` loaded): what a restore into the open profile needs.
    fn window_up(&self) -> bool;
}

/// Search's rows and labels as one snapshot.
pub(crate) struct SearchSnapshot {
    pub rows: Vec<Arc<WindowRow>>,
    pub status: IndexStatus,
    pub labels: Box<dyn Labels>,
}

/// Search.
pub(crate) trait SearchPort: Send + Sync {
    /// `None` when the program has no Search index yet.
    fn snapshot(&self) -> Option<SearchSnapshot>;
}

/// The Device Library backend's calls by name (the window's own JSON shapes).
pub(crate) trait LibraryPort: Send + Sync {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String>;
}

/// The Drivers backend.
pub(crate) trait DriversPort: Send + Sync {
    /// `(key, installed version)`; the version is empty when not installed.
    fn versions(&self) -> Result<Vec<(String, String)>, String>;
    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, String>;
}

/// One OSC message in the Monitor's log.
pub(crate) struct OscEntry {
    pub seq: u64,
    pub time: f64,
    pub direction: &'static str,
    pub address: String,
    /// Each `[type, text]`.
    pub args: Vec<Value>,
    pub peer: String,
    pub matched: Vec<String>,
}

/// OSC's traffic log and sender.
pub(crate) trait OscPort: Send + Sync {
    /// The kept messages, oldest first.
    fn recent(&self) -> Vec<OscEntry>;
    /// The port is open, so traffic is being noted.
    fn listening(&self) -> bool;
    /// Sends by the Send OSC action's own sender; `Err` is why it did not go.
    fn send(&self, request: OscRequest) -> Result<(), String>;
}

/// What the calls read from the program. A port that is `None` answers `not_ready`.
pub(crate) struct Parts {
    pub config: Arc<dyn ConfigOwner>,
    pub test_mode: bool,
    pub state: Option<Arc<dyn EditState>>,
    pub health: Option<Arc<dyn HealthPort>>,
    pub history: Option<Arc<dyn HistoryPort>>,
    pub search: Option<Arc<dyn SearchPort>>,
    pub library: Option<Arc<dyn LibraryPort>>,
    pub modules_dir: Option<PathBuf>,
    pub drivers: Option<Arc<dyn DriversPort>>,
    pub osc: Option<Arc<dyn OscPort>>,
}

impl Parts {
    /// Parts with no ports yet (the tests add the ones they need).
    pub(crate) fn new(config: Arc<dyn ConfigOwner>, test_mode: bool) -> Self {
        Self {
            config,
            test_mode,
            state: None,
            health: None,
            history: None,
            search: None,
            library: None,
            modules_dir: None,
            drivers: None,
            osc: None,
        }
    }
}

// --- helpers -----------------------------------------------------------------------------------

pub(super) fn not_ready() -> CallError {
    CallError::new(
        "The program isn't ready for this yet. Wait a moment, then try again.",
        Code::NotReady,
    )
}

pub(super) fn bad_args(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

pub(super) fn str_arg<'a>(args: &'a Map<String, Value>, name: &str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub(super) fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

pub(super) fn limit_of(args: &Map<String, Value>, default: usize) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .map_or(default, |n| usize::try_from(n).unwrap_or(usize::MAX))
}

fn limit_arg(max: f64, help: &str) -> Arg {
    Arg::new(ArgType::Int).min(1.0).max(max).help(help)
}

fn choices(names: &[&str]) -> Vec<Value> {
    names.iter().map(|n| json!(n)).collect()
}

// --- registration ------------------------------------------------------------------------------

/// Registers the calls (C1 calls this once the program's pieces exist, before the pipe opens).
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        let handler: Handler = Arc::new(move |args| work(&parts, args));
        api.register(name, spec, handler);
    };
    let areas: Vec<Value> = AREAS.iter().map(|(name, _)| json!(name)).collect();
    add(
        "health.list",
        CallSpec::new(
            "The open profile's Health findings {check?, limit?}, with the plugins' notices as their own part.",
        )
        .arg(
            "check",
            Arg::new(ArgType::Str)
                .help("Only this check.")
                .choices(choices(&gremlin_core::health::CHECKS)),
        )
        .arg("limit", limit_arg(1000.0, "How many rows (200 if not given).")),
        data::health_list,
    );
    add(
        "history.list",
        CallSpec::new("History's entries, newest first {area?, limit?, offset?, since?}.")
            .arg(
                "area",
                Arg::new(ArgType::Str)
                    .help("Only this area.")
                    .choices(areas),
            )
            .arg(
                "limit",
                limit_arg(500.0, "How many entries (50 if not given)."),
            )
            .arg(
                "offset",
                Arg::new(ArgType::Int).min(0.0).help("Entries to skip."),
            )
            .arg(
                "since",
                Arg::new(ArgType::Float).help("Only entries at or after this Unix time."),
            ),
        data::history_list,
    );
    add(
        "history.restore",
        CallSpec::new(
            "Puts back one History entry's version {id, which?, outside_ok?, discard?}; settings entries that include the control switch are refused.",
        )
        .main_thread()
        .timeout(LONG_TIMEOUT)
        .arg("id", Arg::new(ArgType::Str).required().help("The entry's id, from history.list."))
        .arg(
            "which",
            Arg::new(ArgType::Str)
                .help("before (default) or after.")
                .choices(choices(&["before", "after"])),
        )
        .arg(
            "outside_ok",
            Arg::new(ArgType::Bool).help("Allow writing a profile copy outside the profile folders."),
        )
        .arg(
            "discard",
            Arg::new(ArgType::Bool)
                .help("Allow replacing an input of the open profile that has unsaved changes."),
        ),
        data::history_restore,
    );
    add(
        "search.query",
        CallSpec::new("Searches the Search index {query, case?, word?, regex?, source?, limit?}.")
            .arg(
                "query",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The text, as typed in Search."),
            )
            .arg("case", Arg::new(ArgType::Bool).help("Match case."))
            .arg("word", Arg::new(ArgType::Bool).help("Whole words."))
            .arg(
                "regex",
                Arg::new(ArgType::Bool).help("A regular expression."),
            )
            .arg(
                "source",
                Arg::new(ArgType::Str)
                    .help("all (default), open, profile or library.")
                    .choices(choices(&["all", "open", "profile", "library"])),
            )
            .arg(
                "limit",
                limit_arg(500.0, "How many rows (100 if not given)."),
            ),
        data::search_query,
    );
    add(
        "library.list",
        CallSpec::new("The Device Library's devices and configurations {search?}.")
            .main_thread()
            .arg(
                "search",
                Arg::new(ArgType::Str).help("Only devices that match this text."),
            ),
        library::library_list,
    );
    add(
        "library.get",
        CallSpec::new(
            "One Library configuration or device {key, part?, choices?}: contents, edited, inputs or the plan of Make Active.",
        )
        .main_thread()
        .arg("key", Arg::new(ArgType::Str).required().help("A configuration or device key, from library.list."))
        .arg(
            "part",
            Arg::new(ArgType::Str)
                .help("contents (default), edited, inputs or plan.")
                .choices(choices(&["contents", "edited", "inputs", "plan"])),
        )
        .arg("choices", Arg::new(ArgType::Object).help("For plan: the window's choices.")),
        library::library_get,
    );
    add(
        "library.apply",
        CallSpec::new(
            "Makes a Library configuration active {key, confirm, edits?, choices?}; needs confirm: true. Library Undo puts it back.",
        )
        .main_thread()
        .timeout(LONG_TIMEOUT)
        .arg("key", Arg::new(ArgType::Str).required().help("The configuration's key."))
        .arg("confirm", Arg::new(ArgType::Bool).required().help("Must be true."))
        .arg(
            "edits",
            Arg::new(ArgType::Str)
                .help("What to do with the stick's edits: new, replace or drop.")
                .choices(choices(&["new", "replace", "drop"])),
        )
        .arg("choices", Arg::new(ArgType::Object).help("The window's choices.")),
        library::library_apply,
    );
    add(
        "modules.get",
        CallSpec::new(
            "The module files {device?}: claims, names, the file path and last write, calibrated axes; damaged files are listed apart.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str).help("A device's name, folder or id."),
        ),
        modules_get,
    );
    add(
        "settings.get",
        CallSpec::new("Reads stored settings {key? | prefix?}, exposed in Options or not.")
            .arg(
                "key",
                Arg::new(ArgType::Str).help("\"section/group/name\"."),
            )
            .arg(
                "prefix",
                Arg::new(ArgType::Str).help("List the settings whose key starts with this."),
            ),
        settings_get,
    );
    add(
        "settings.flush",
        CallSpec::new("Writes the settings file now."),
        |p, _| {
            p.config.flush();
            Ok(json!({"flushed": true}))
        },
    );
    add(
        "drivers.status",
        CallSpec::new(
            "vJoy, ViGEmBus and HidHide: installed, version, state {devices?}; read only.",
        )
        .timeout(LONG_TIMEOUT)
        .arg(
            "devices",
            Arg::new(ArgType::Bool).help("List vJoy's devices (true if not given)."),
        ),
        drivers_status,
    );
    add(
        "osc.recent",
        CallSpec::new("OSC messages the Monitor kept {after?, limit?, direction?}: entries, next, first, listening.")
            .arg("after", Arg::new(ArgType::Int).min(0.0).help("A marker: the next an earlier answer gave."))
            .arg("limit", limit_arg(200.0, "How many (200 if not given)."))
            .arg(
                "direction",
                Arg::new(ArgType::Str).help("in or out.").choices(choices(&["in", "out"])),
            ),
        osc_recent,
    );
    // Batch 2: library.save, library.copy, library.swap.
    library::register_more(api, &parts);
    if parts.test_mode {
        add(
            "osc.send",
            CallSpec::new("Test mode: sends an OSC message the Send OSC action's way {target, address, args?}.")
                .arg("target", Arg::new(ArgType::Str).required().help("A target id, or reply."))
                .arg("address", Arg::new(ArgType::Str).required().help("The address, starting with /."))
                .arg("args", Arg::new(ArgType::List).help("Each {value, type?}; type auto, int, float, bool or text.")),
            osc_send,
        );
    }
}

// --- modules.get -------------------------------------------------------------------------------

fn module_json(m: &gremlin_core::modules::Module) -> Value {
    let path = m.dir.join(gremlin_core::modules::MODULE_FILE);
    let list = |set: &std::collections::BTreeSet<u32>| set.iter().copied().collect::<Vec<u32>>();
    json!({
        "slug": m.slug,
        "folder": m.dir.display().to_string(),
        "name": m.name,
        "id": m.folder_id,
        "bound_guid": m.bound_guid,
        "kind": if m.is_output() { "output" } else { "input" },
        "claims": {
            "axes": list(&m.claim.axes),
            "buttons": list(&m.claim.buttons),
            "hats": list(&m.claim.hats),
            "keys": m.claim.keys.len(),
            "keys_chosen": m.claim.keys_chosen,
        },
        "names": m.claim.friendly,
        "calibrated_axes": m.calibration.keys().copied().collect::<Vec<u32>>(),
        "path": path.display().to_string(),
        "modified": stamp_of(&path),
    })
}

/// A file's last write as Unix seconds (null when it can't be read): the change stamp the
/// module file carries (control API batch 2: modules.get shows it, module.set changes it).
fn stamp_of(path: &std::path::Path) -> Value {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(Value::Null, |d| json!(d.as_secs_f64()))
}

/// The device folders whose `module.json` exists but can't be read: (folder, file, why).
/// `read_modules` leaves such a file out, so a damaged one is listed apart (the program
/// blocks the device's inputs until it is fixed).
pub(super) fn damaged_modules(dir: &std::path::Path) -> Vec<(String, PathBuf, String)> {
    gremlin_core::modules::read_folders(dir)
        .into_iter()
        .filter_map(|folder| {
            let file = folder.path.join(gremlin_core::modules::MODULE_FILE);
            let reason = gremlin_core::module_file_io::damage_reason(&file);
            let slug = folder.path.file_name()?.to_string_lossy().into_owned();
            (!reason.is_empty()).then_some((slug, file, reason))
        })
        .collect()
}

/// The module that `want` (trimmed and lower-cased) names: its name, folder, id or bound id in
/// any case, and a bound id in any form (braces, dashes or none: `guid_key`).
pub(super) fn matches_module(m: &gremlin_core::modules::Module, want: &str) -> bool {
    [&m.name, &m.slug, &m.folder_id, &m.bound_guid]
        .iter()
        .any(|n| !n.is_empty() && n.to_lowercase() == want)
        || (!m.bound_guid.is_empty()
            && gremlin_core::modules::guid_key(&m.bound_guid)
                == gremlin_core::modules::guid_key(want))
}

fn modules_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let dir = p.modules_dir.as_ref().ok_or_else(not_ready)?;
    let asked = str_arg(args, "device").trim();
    let want = asked.to_lowercase();
    let mut found = Vec::new();
    for m in gremlin_core::modules::read_modules(dir) {
        if !want.is_empty() && !matches_module(&m, &want) {
            continue;
        }
        found.push(module_json(&m));
    }
    let damaged: Vec<Value> = damaged_modules(dir)
        .into_iter()
        .filter(|(slug, ..)| want.is_empty() || slug.to_lowercase() == want)
        .map(|(slug, file, reason)| {
            json!({"slug": slug, "path": file.display().to_string(), "damaged": reason})
        })
        .collect();
    if !want.is_empty() && found.is_empty() && damaged.is_empty() {
        return Err(CallError::new(
            format!("There's no module file for '{asked}'."),
            Code::NotFound,
        ));
    }
    Ok(json!({"modules": found, "damaged": damaged}))
}

// --- settings.get ------------------------------------------------------------------------------

fn setting_value(value: &Setting) -> Value {
    match value {
        Setting::Text(t) | Setting::Path(t) => json!(t),
        Setting::Int(i) => json!(i),
        Setting::Float(f) => json!(f),
        Setting::Bool(b) => json!(b),
        Setting::Hat(h) => json!(h.name()),
        Setting::Json(v) => v.clone(),
    }
}

fn setting_json(config: &dyn ConfigOwner, s: &str, g: &str, n: &str) -> Result<Value, CallError> {
    let fault = |e: gremlin_core::error::GremlinError| CallError::failed(e.to_string());
    let kind = config.data_type(s, g, n).map_err(fault)?;
    let value = config.value(s, g, n).map_err(fault)?;
    let description = config.description(s, g, n).map_err(fault)?;
    Ok(json!({
        "key": format!("{s}/{g}/{n}"),
        "value": setting_value(&value),
        "type": kind.name(),
        "exposed": config.entries(s, g).iter().any(|e| e == n),
        "description": description,
    }))
}

fn settings_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let config: &dyn ConfigOwner = &*p.config;
    let key = str_arg(args, "key");
    if !key.is_empty() {
        let parts: Vec<&str> = key.split('/').collect();
        if parts.len() != 3 || parts.iter().any(|s| s.is_empty()) {
            return Err(bad_args("A setting key is \"section/group/name\"."));
        }
        if !config.exists(parts[0], parts[1], parts[2]) {
            return Err(CallError::new(
                format!("There's no setting named '{key}'."),
                Code::NotFound,
            ));
        }
        return setting_json(config, parts[0], parts[1], parts[2]);
    }
    let prefix = str_arg(args, "prefix");
    if prefix.is_empty() {
        return Ok(json!({"sections": config.sections()}));
    }
    let mut found = Vec::new();
    for s in config.sections() {
        for g in config.groups(&s) {
            for n in config.entries(&s, &g) {
                if format!("{s}/{g}/{n}").starts_with(prefix) {
                    found.push(setting_json(config, &s, &g, &n)?);
                }
            }
        }
    }
    Ok(json!({"settings": found}))
}

// --- drivers.status ----------------------------------------------------------------------------

fn drivers_status(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.drivers.as_ref().ok_or_else(not_ready)?;
    let versions = port.versions().map_err(CallError::failed)?;
    let devices = args.get("devices").and_then(Value::as_bool).unwrap_or(true);
    let mut out = Vec::new();
    for info in hd::DRIVERS.iter() {
        let installed = versions
            .iter()
            .find(|(key, _)| key == info.key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let status = hd::status_of(info, &installed);
        let mut row = json!({
            "key": info.key,
            "name": info.name,
            "installed": !installed.is_empty(),
            "version": installed,
            "bundled": info.bundled_version,
            "state": status.state,
        });
        if devices && info.key == "vjoy" {
            match port.vjoy_devices() {
                Ok(list) => {
                    row["devices"] = Value::Array(
                        list.iter()
                            .map(|d| {
                                json!({"id": d.id, "axes": d.axes, "buttons": d.buttons, "hats": d.hats})
                            })
                            .collect(),
                    );
                }
                Err(text) => row["devices_error"] = json!(text),
            }
        }
        out.push(row);
    }
    Ok(json!({"drivers": out}))
}

// --- osc ---------------------------------------------------------------------------------------

fn osc_recent(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.osc.as_ref().ok_or_else(not_ready)?;
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let limit = limit_of(args, 200);
    let direction = args.get("direction").and_then(Value::as_str);
    let all = port.recent();
    let first = all.first().map_or(0, |e| e.seq);
    let mut next = after;
    let mut entries = Vec::new();
    for e in all {
        if e.seq <= after || direction.is_some_and(|d| d != e.direction) {
            continue;
        }
        if entries.len() >= limit {
            break;
        }
        next = e.seq;
        entries.push(json!({
            "seq": e.seq,
            "time": e.time,
            "direction": e.direction,
            "address": e.address,
            "args": e.args,
            "peer": e.peer,
            "matched": e.matched,
        }));
    }
    Ok(json!({"entries": entries, "next": next, "first": first, "listening": port.listening()}))
}

fn osc_arg(item: &Value) -> Result<gremlin_core::output::OscArg, CallError> {
    use gremlin_core::output::{OscArg, OscType, OscValue};
    let value = item.get("value").unwrap_or(item);
    let named = item.get("type").and_then(Value::as_str);
    let mut kind = match named {
        None | Some("auto") => OscType::Auto,
        Some("i") => OscType::Int,
        Some("f") => OscType::Float,
        Some("b") => OscType::Bool,
        Some("s") => OscType::Text,
        Some(other) => OscType::from_name(other).ok_or_else(|| {
            bad_args(format!(
                "'{other}' isn't an OSC type: auto, int, float, bool or text."
            ))
        })?,
    };
    let value = match value {
        Value::Bool(b) => {
            if named.is_none() {
                kind = OscType::Bool;
            }
            OscValue::Number(if *b { 1.0 } else { 0.0 })
        }
        Value::Number(n) => OscValue::Number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => OscValue::Text(s.clone()),
        _ => return Err(bad_args("An OSC value is a number, text or true/false.")),
    };
    Ok(OscArg { value, kind })
}

fn osc_send(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.osc.as_ref().ok_or_else(not_ready)?;
    let address = str_arg(args, "address");
    if !address.starts_with('/') {
        return Err(bad_args("An OSC address starts with /."));
    }
    let list = args.get("args").and_then(Value::as_array);
    let values = list
        .map(|items| items.iter().map(osc_arg).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();
    let request = OscRequest {
        target: str_arg(args, "target").to_owned(),
        address: address.to_owned(),
        args: values,
        source: "API".to_owned(),
    };
    port.send(request)
        .map_err(|why| CallError::new(why, Code::Refused))?;
    Ok(json!({"sent": true}))
}
