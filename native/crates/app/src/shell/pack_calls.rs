// SPDX-License-Identifier: GPL-3.0-only

//! The control API's device pack calls (control API batch 2, `claude/plans/2026-12-19-control-api`
//! CONTRACT-2 / study2-data section 1; spec page 13): `device.export` and `device.import`.
//!
//! This file owns no rules. Both calls go through `DevicePackRules`, the same slots the Export /
//! Import Device window calls, over the installed `PackBackend`; it only shapes the JSON and
//! applies the API's controls:
//!
//! - `device.export` writes a `.gmap` file (it touches neither the open profile nor History or
//!   the Library). It is refused with `busy` while the Export Device window is open (answer 3a),
//!   so the API and the window never take each other's result. The export itself runs on the
//!   backend's own program thread; the call looks at it from the API thread with short hops to
//!   Qt's main thread (the profile is lent there) and answers the result, or
//!   `{started, running}` when it is still going after the long limit (`status: true` reads it
//!   later). `peek: true` only measures.
//! - `device.import` is a preview unless `confirm: true` (answer 1a). With it the rules' own
//!   refusals come first (the profile runs, a missing mode), then the autosave of a source
//!   device, then the import, as one History entry marked "by API". Restore Import is the
//!   reversal: `undo` with scope `pack` ([`undo_import`]); a second import replaces it.
//!
//! The rules' answers are the window's JSON texts; [`PackPort`] holds them so tests use a fake.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{
    Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler, LONG_TIMEOUT,
};
use gremlin_core::profile_model::refusal::PROFILE_RUNNING;
use gremlin_ui::device_pack_window::{self as win, DevicePackRules, Event, PackBackend};
use gremlin_ui::main_thread_qt::QtMainThread;
use serde_json::{json, Map, Value};

use crate::test_mode::Engine;

/// The words of the rule that nothing is imported while a Run goes (08 S118).
const RUNNING_TEXT: &str = PROFILE_RUNNING;
/// The call looks at a running export this long before it answers `running`.
const EXPORT_WAIT: Duration = Duration::from_secs(24);
/// One look at the export is one hop: the main thread must answer within this.
const HOP_LIMIT: Duration = Duration::from_secs(5);
/// Between two looks at a running export.
const LOOK_EVERY: Duration = Duration::from_millis(100);

// --- the ports ---------------------------------------------------------------------------------

/// What the calls ask of the Export / Import Device rules. Each answer is the rules' JSON text
/// (`Err`: the exception text of a slot that raised). All run on Qt's main thread.
pub(crate) trait PackPort: Send + Sync {
    /// `packDevices`: `{ok, devices: [{name, guid, label, hasFile, canExport, ...}]}`.
    fn devices(&self) -> Result<String, String>;
    /// `peekPackDeviceById`.
    fn peek_device(&self, name: &str, guid: &str) -> Result<String, String>;
    /// `peekPackSize`.
    fn peek_size(&self, name: &str, guid: &str, options: &str) -> Result<String, String>;
    /// `exportPackAsync`: `{ok, started}` or why not (`busy`, `ask`, `error`).
    fn start_export(&self, name: &str, dest: &str, options: &str) -> Result<String, String>;
    /// An export is being written.
    fn exporting(&self) -> bool;
    /// The finished export's result, once.
    fn take_result(&self) -> Option<String>;
    /// `previewPackImport`.
    fn preview_import(&self, path: &str, target: &str, selection: &str) -> Result<String, String>;
    /// `dropPackPreview`.
    fn drop_preview(&self);
    /// `importPack`.
    fn import(&self, path: &str, target: &str, selection: &str) -> Result<String, String>;
    /// `canUndoPackImport`.
    fn can_undo(&self) -> bool;
    /// `undoPackImport(force)`.
    fn undo_import(&self, force: bool) -> Result<String, String>;
}

/// A job for Qt's main thread and its answer; `None` when it did not run in time.
type Job = Box<dyn FnOnce() -> Result<Value, CallError> + Send>;
type Hop = Arc<dyn Fn(Duration, Job) -> Option<Result<Value, CallError>> + Send + Sync>;

/// What the calls read and ask of the program.
pub(crate) struct World {
    pub port: Arc<dyn PackPort>,
    /// A Run is going.
    pub running: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The Export / Import Device window is open.
    pub window_open: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Runs a job on Qt's main thread (inline in tests).
    pub hop: Hop,
    /// Between two looks at a running export.
    pub look_every: Duration,
    /// How long the call looks at a running export.
    pub export_wait: Duration,
}

// --- the real ports ----------------------------------------------------------------------------

/// The installed rules, built per call as the window's model does.
struct ProgramPack;

fn rules() -> Result<DevicePackRules<dyn PackBackend>, String> {
    win::backend()
        .map(DevicePackRules::from_arc)
        .ok_or_else(|| "The Export / Import Device pages aren't ready yet.".to_owned())
}

/// The log lines the rules queued, by target `system` as the window logs them.
fn log_events(events: Vec<Event>) {
    for event in events {
        match event {
            Event::LogException(text, why) => ::log::error!(target: "system", "{text}\n{why}"),
            Event::PackExportingChanged | Event::PackExported(_) => {}
        }
    }
}

impl PackPort for ProgramPack {
    fn devices(&self) -> Result<String, String> {
        rules()?.pack_devices().map_err(|e| e.to_string())
    }

    fn peek_device(&self, name: &str, guid: &str) -> Result<String, String> {
        rules()?
            .peek_pack_device_by_id(name, guid)
            .map_err(|e| e.to_string())
    }

    fn peek_size(&self, name: &str, guid: &str, options: &str) -> Result<String, String> {
        rules()?
            .peek_pack_size(name, guid, options)
            .map_err(|e| e.to_string())
    }

    fn start_export(&self, name: &str, dest: &str, options: &str) -> Result<String, String> {
        let mut rules = rules()?;
        // The worker's own log lines go to the log; the result waits in the backend.
        let answer = rules
            .export_pack_async(name, dest, options, Box::new(log_events))
            .map_err(|e| e.to_string());
        log_events(rules.take_events());
        answer
    }

    fn exporting(&self) -> bool {
        win::backend().is_some_and(|b| b.export_running())
    }

    fn take_result(&self) -> Option<String> {
        win::backend().and_then(|b| b.export_take_result())
    }

    fn preview_import(&self, path: &str, target: &str, selection: &str) -> Result<String, String> {
        rules()?
            .preview_pack_import(path, target, selection)
            .map_err(|e| e.to_string())
    }

    fn drop_preview(&self) {
        if let Ok(rules) = rules() {
            let _ = rules.drop_pack_preview();
        }
    }

    fn import(&self, path: &str, target: &str, selection: &str) -> Result<String, String> {
        let mut rules = rules()?;
        let answer = rules
            .import_pack(path, target, selection)
            .map_err(|e| e.to_string());
        log_events(rules.take_events());
        answer
    }

    fn can_undo(&self) -> bool {
        rules()
            .and_then(|r| r.can_undo_pack_import().map_err(|e| e.to_string()))
            .unwrap_or(false)
    }

    fn undo_import(&self, force: bool) -> Result<String, String> {
        rules()?.undo_pack_import(force).map_err(|e| e.to_string())
    }
}

/// Runs a job on Qt's main thread and brings its answer back within `left`.
fn qt_hop(left: Duration, job: Job) -> Option<Result<Value, CallError>> {
    // A job the window thread hasn't started when the caller gives up is dropped (13 S28).
    super::window_calls::hop(&QtMainThread, left, job).ok()
}

/// Registers `device.export` and `device.import` (the program's wiring calls this once the
/// engine exists, next to the other batch calls).
pub(crate) fn register(api: &ControlApi, engine: Arc<Engine>) {
    register_over(
        api,
        Arc::new(World {
            port: Arc::new(ProgramPack),
            running: Arc::new(move || engine.run_active()),
            window_open: Arc::new(|| gremlin_ui::device_pack_model::windows_open() > 0),
            hop: Arc::new(qt_hop),
            look_every: LOOK_EVERY,
            export_wait: EXPORT_WAIT,
        }),
    );
}

/// `undo` with scope `pack`: Restore Import over the installed rules. `running` is the Run
/// state (the import is not taken back while a profile runs); `force` takes it back although
/// the device was changed after the import.
pub(crate) fn undo_import(running: bool, force: bool) -> Result<Value, CallError> {
    undo_over(&ProgramPack, running, force)
}

/// What `undo.list` says of this scope: whether an import can be taken back.
pub(crate) fn undo_state() -> Value {
    json!({"can_undo": ProgramPack.can_undo()})
}

// --- registration ------------------------------------------------------------------------------

pub(crate) fn register_over(api: &ControlApi, world: Arc<World>) {
    let w = Arc::clone(&world);
    let handler: Handler = Arc::new(move |args| device_export(&w, args));
    api.register(
        "device.export",
        CallSpec::new(
            "Writes a device file (.gmap) {device, path, modes?, author?, note?, overwrite?, peek?, status?}. The file holds the device's setup, map, calibration and the profile's bindings for it; keys, addresses and sounds are cleaned out as in the window. Refused with busy while the Export Device window is open; peek: true only measures; status: true reads a running export's result.",
        )
        .waits()
        .timeout(LONG_TIMEOUT)
        .arg("device", Arg::new(ArgType::Str).help("The device's shown name, or its id."))
        .arg("path", Arg::new(ArgType::Str).help("The file's full path (.gmap is added); never inside the module folder."))
        .arg("modes", Arg::new(ArgType::List).help("Only these modes' bindings (all if not given)."))
        .arg("author", Arg::new(ArgType::Str).help("Written in the file."))
        .arg("note", Arg::new(ArgType::Str).help("Written in the file."))
        .arg("overwrite", Arg::new(ArgType::Bool).help("Replace the file if it is there."))
        .arg("peek", Arg::new(ArgType::Bool).help("Only measure: bytes, size text, modes. Writes nothing."))
        .arg("status", Arg::new(ArgType::Bool).help("Read a running export: running and its result.")),
        handler,
    );
    let w = world;
    let handler: Handler = Arc::new(move |args| device_import(&w, args));
    api.register(
        "device.import",
        CallSpec::new(
            "Reads a device file {path, device?, target?, selection?, confirm?}. A preview (the plan) unless confirm: true; it can replace a device's setup, maps, appearance and calibration and add bindings and modes to the open profile. Refused while a profile runs. `undo` with scope pack takes it back; a later import replaces that undo.",
        )
        .main_thread()
        .timeout(LONG_TIMEOUT)
        .arg("path", Arg::new(ArgType::Str).required().help("The .gmap file's full path."))
        .arg("device", Arg::new(ArgType::Str).help("The target device's shown name."))
        .arg("target", Arg::new(ArgType::Str).help("new (a separate device), or the target device's id."))
        .arg("selection", Arg::new(ArgType::Object).help("{items, outputs, createLogical, targetGuid, links}: which pieces to take (every piece if not given)."))
        .arg("confirm", Arg::new(ArgType::Bool).help("true: import. Without it only the plan is answered.")),
        handler,
    );
}

// --- helpers -----------------------------------------------------------------------------------

fn text_arg<'a>(args: &'a Map<String, Value>, name: &str) -> &'a str {
    args.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn not_ready(text: &str) -> CallError {
    CallError::new(text, Code::NotReady)
}

/// The rules' text as JSON; a slot that raised is a failure.
fn parsed(answer: Result<String, String>) -> Result<Value, CallError> {
    let text =
        answer.map_err(|why| CallError::failed(format!("The device pack rules failed: {why}")))?;
    serde_json::from_str(&text).map_err(|_| {
        CallError::failed("The device pack rules gave an answer the program couldn't read.")
    })
}

/// The refusal an `{ok: false}` answer carries: the running rule is `not_ready`, a missing file
/// `not_found`, anything else `refused`.
fn refused_by(answer: &Value) -> CallError {
    let text = answer["error"]
        .as_str()
        .filter(|t| !t.is_empty())
        .unwrap_or("The device pack couldn't do that.");
    let code = if text == RUNNING_TEXT {
        Code::NotReady
    } else if text.contains("couldn't find that file") {
        Code::NotFound
    } else {
        Code::Refused
    };
    CallError::new(text, code)
}

/// Runs `job` on Qt's main thread and brings its answer back.
fn on_main(
    w: &Arc<World>,
    job: impl FnOnce(&World) -> Result<Value, CallError> + Send + 'static,
) -> Result<Value, CallError> {
    let world = Arc::clone(w);
    (w.hop)(HOP_LIMIT, Box::new(move || job(&world))).unwrap_or_else(|| {
        Err(CallError::new(
            "The program's window thread did not answer in time.",
            Code::Timeout,
        ))
    })
}

fn is_absolute(path: &str) -> bool {
    std::path::Path::new(&win::paths::to_local_path(path)).is_absolute()
}

// --- device.export -----------------------------------------------------------------------------

/// The export options text the rules read (`_pack_options`, `replace`).
fn export_options(args: &Map<String, Value>, guid: &str) -> Result<String, CallError> {
    let mut options = Map::new();
    if let Some(modes) = args.get("modes") {
        let ok = modes
            .as_array()
            .is_some_and(|l| l.iter().all(Value::is_string));
        if !ok {
            return Err(bad("modes is a list of mode names."));
        }
        options.insert("modes".into(), modes.clone());
    }
    for key in ["author", "note"] {
        if let Some(text) = args.get(key).and_then(Value::as_str) {
            options.insert(key.into(), json!(text));
        }
    }
    if !guid.is_empty() {
        options.insert("guid".into(), json!(guid));
    }
    if flag(args, "overwrite") {
        options.insert("replace".into(), json!(true));
    }
    Ok(Value::Object(options).to_string())
}

/// The device the call names, by its shown name, label or id: `(name, guid)`.
fn find_device(w: &Arc<World>, asked: &str) -> Result<(String, String), CallError> {
    let asked = asked.to_owned();
    let found = on_main(w, move |w| {
        let list = parsed(w.port.devices())?;
        let text = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_owned();
        let rows = list["devices"].as_array().cloned().unwrap_or_default();
        // The one device match (13 S124): an id, or a name by the naming rule.
        let candidates: Vec<gremlin_core::device_match::Candidate> = rows
            .iter()
            .map(|r| gremlin_core::device_match::Candidate {
                guid: text(r, "guid"),
                names: vec![text(r, "name"), text(r, "label")],
            })
            .collect();
        let row = match gremlin_core::device_match::find(&candidates, &asked) {
            gremlin_core::device_match::Found::One(guid) => {
                rows.into_iter().find(|r| text(r, "guid") == guid)
            }
            gremlin_core::device_match::Found::Several(ids) => {
                return Err(CallError::new(
                    format!("Several devices are called '{asked}': {}.", ids.join(", ")),
                    Code::BadArgs,
                ));
            }
            gremlin_core::device_match::Found::Missing => None,
        };
        match row {
            Some(row) => Ok(json!({"name": row["name"], "guid": row["guid"]})),
            None => Err(CallError::new(
                format!("There's no device '{asked}' to export. modules.get lists the devices with a module file."),
                Code::NotFound,
            )),
        }
    })?;
    Ok((
        found["name"].as_str().unwrap_or_default().to_owned(),
        found["guid"].as_str().unwrap_or_default().to_owned(),
    ))
}

fn device_export(w: &Arc<World>, args: &Map<String, Value>) -> Result<Value, CallError> {
    if (w.window_open)() {
        return Err(CallError::new(
            "The Export Device window is open. Close it, then try again.",
            Code::Busy,
        ));
    }
    if flag(args, "status") {
        return on_main(w, |w| Ok(export_status(w)));
    }
    let asked = text_arg(args, "device");
    if asked.is_empty() {
        return Err(bad("Give device: the device's shown name or id."));
    }
    let (name, guid) = find_device(w, asked)?;
    let options = export_options(args, &guid)?;
    if flag(args, "peek") {
        let (n, g, o) = (name.clone(), guid.clone(), options.clone());
        return on_main(w, move |w| {
            let device = parsed(w.port.peek_device(&n, &g))?;
            if device["ok"] != json!(true) {
                return Err(refused_by(&device));
            }
            let size = parsed(w.port.peek_size(&n, &g, &o))?;
            if size["ok"] != json!(true) {
                return Err(refused_by(&size));
            }
            Ok(json!({
                "peek": true,
                "device": n,
                "bytes": size["bytes"],
                "sizeText": size["sizeText"],
                "modes": device["modes"],
            }))
        });
    }
    let path = text_arg(args, "path").to_owned();
    if path.is_empty() || !is_absolute(&path) {
        return Err(bad(
            "Give path: the file's full path, such as C:\\Exports\\stick.gmap.",
        ));
    }
    let dest = win::paths::with_gmap(&win::paths::to_local_path(&path));
    // S105: the window backend only asks when it had to add `.gmap`; an existing file typed
    // exactly would be replaced silently, so the call checks the final path itself.
    if !flag(args, "overwrite") && std::path::Path::new(&dest).exists() {
        return Err(CallError::new(
            format!("{dest} is already there. Give overwrite: true to replace it."),
            Code::Refused,
        ));
    }
    let (n, d, o) = (name.clone(), path, options);
    on_main(w, move |w| {
        let started = parsed(w.port.start_export(&n, &d, &o))?;
        if started["ok"] == json!(true) {
            return Ok(started);
        }
        if started["busy"] == json!(true) {
            return Err(CallError::new(
                started["error"]
                    .as_str()
                    .unwrap_or("An export is still being written."),
                Code::Busy,
            ));
        }
        if started["ask"] == json!(true) {
            let text = started["error"]
                .as_str()
                .unwrap_or("The file is already there.");
            return Err(CallError::new(
                format!("{text} Give overwrite: true to replace it."),
                Code::Refused,
            ));
        }
        Err(refused_by(&started))
    })?;
    // The export runs on the backend's thread: look at it until it ends or the wait is up.
    let clock = gremlin_core::clock::program();
    let began = clock.monotonic();
    loop {
        clock.sleep(w.look_every);
        let status = on_main(w, |w| Ok(export_status(w)))?;
        if status["running"] == json!(false) {
            return finished(&status, &name, &dest);
        }
        if clock.monotonic().saturating_sub(began) >= w.export_wait {
            return Ok(json!({
                "ok": true,
                "started": true,
                "running": true,
                "device": name,
                "path": dest,
                "note": "The export is still being written. Ask device.export with status: true.",
            }));
        }
    }
}

/// `{running}` while it goes; `{running: false, result}` (the parsed result, or null when a
/// window took it) when it ended.
fn export_status(w: &World) -> Value {
    if w.port.exporting() {
        return json!({"running": true});
    }
    let result = w
        .port
        .take_result()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or(Value::Null);
    json!({"running": false, "result": result})
}

fn finished(status: &Value, device: &str, dest: &str) -> Result<Value, CallError> {
    let result = &status["result"];
    if result.is_null() {
        return Err(CallError::failed(
            "The export ended, but its result wasn't kept.",
        ));
    }
    if result["ok"] != json!(true) {
        return Err(CallError::failed(
            result["error"].as_str().unwrap_or("The export failed."),
        ));
    }
    let mut out = result.as_object().cloned().unwrap_or_default();
    out.insert("device".into(), json!(device));
    out.insert("path".into(), json!(dest));
    if !out.contains_key("bytes") {
        if let Ok(meta) = std::fs::metadata(dest) {
            out.insert("bytes".into(), json!(meta.len()));
        }
    }
    out.insert("ok".into(), json!(true));
    Ok(Value::Object(out))
}

// --- device.import -----------------------------------------------------------------------------

/// The selection text the rules read: the given selection, with `target` put in it. Empty when
/// nothing is chosen (the rules then take every piece the file has).
fn selection_text(args: &Map<String, Value>) -> Result<String, CallError> {
    let mut chosen = match args.get("selection") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(bad("selection is an object: {items, outputs, ...}.")),
    };
    if chosen.get("items").is_some_and(|v| !v.is_array()) {
        return Err(bad("selection.items is a list of the pieces' ids."));
    }
    if chosen.get("outputs").is_some_and(|v| !v.is_object()) {
        return Err(bad("selection.outputs is an object: {output: target}."));
    }
    match text_arg(args, "target") {
        "" => {}
        "new" => {
            chosen.insert("target".into(), json!("new"));
        }
        id => {
            chosen.insert("targetGuid".into(), json!(id));
        }
    }
    Ok(if chosen.is_empty() {
        String::new()
    } else {
        Value::Object(chosen).to_string()
    })
}

fn device_import(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = text_arg(args, "path");
    if path.is_empty() || !is_absolute(path) {
        return Err(bad(
            "Give path: the .gmap file's full path, such as C:\\Exports\\stick.gmap.",
        ));
    }
    let device = text_arg(args, "device");
    let selection = selection_text(args)?;
    if !flag(args, "confirm") {
        let plan = parsed(w.port.preview_import(path, device, &selection));
        w.port.drop_preview();
        let plan = plan?;
        if plan["ok"] == json!(false) {
            return Err(refused_by(&plan));
        }
        return Ok(json!({
            "applied": false,
            "plan": plan,
            "note": "A preview: nothing was changed. Add confirm: true to import.",
        }));
    }
    if (w.running)() {
        return Err(not_ready(RUNNING_TEXT));
    }
    let done =
        gremlin_core::history::made_by("api", || parsed(w.port.import(path, device, &selection)))?;
    if done["ok"] != json!(true) {
        return Err(refused_by(&done));
    }
    // The import changed the open profile outside the API journal: its steps no longer apply.
    super::data_calls::forget_api_steps();
    let mut out = done.as_object().cloned().unwrap_or_default();
    out.insert("applied".into(), json!(true));
    out.insert(
        "undo".into(),
        json!("undo with scope pack takes it back; the next import replaces this undo."),
    );
    Ok(Value::Object(out))
}

// --- undo, scope pack --------------------------------------------------------------------------

fn undo_over(port: &dyn PackPort, running: bool, force: bool) -> Result<Value, CallError> {
    if running {
        return Err(not_ready(RUNNING_TEXT));
    }
    if !port.can_undo() {
        return Err(CallError::new(
            "There is no device import to undo.",
            Code::Refused,
        ));
    }
    let answer = parsed(port.undo_import(force))?;
    if answer["ok"] == json!(true) {
        let report = answer["report"].as_str().unwrap_or_default();
        let text = if report.is_empty() {
            "Undid: device import".to_owned()
        } else {
            format!("Undid: device import. {report}")
        };
        return Ok(json!({"ok": true, "scope": "pack", "text": text}));
    }
    if answer["ask"] == json!(true) {
        let changed = answer["changed"].to_string();
        return Err(CallError::new(
            format!(
                "The device changed after the import ({changed}). Give force: true to undo it anyway."
            ),
            Code::Refused,
        ));
    }
    Err(refused_by(&answer))
}

#[cfg(test)]
mod tests;
