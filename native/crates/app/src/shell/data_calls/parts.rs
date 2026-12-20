// SPDX-License-Identifier: GPL-3.0-only

//! Control API batch 2 (D5 PROFILE2): `profile.settings`, `scripts.list` / `scripts.set`,
//! `modes.add` / `modes.rename` / `modes.remove`. Same rules as the rest of `data_calls`:
//! every call forwards to the owner the pages use (`ProfileModel::edit_settings`, the Scripts
//! page's `ScriptList`, Manage Modes' `ModeHierarchy`), runs on the main thread, and answers a
//! coded error where the owner would silently do nothing (a Run going, a taken name, a bad
//! value). Spec: program map 13 (batch 2 answers 2a, 4a).
//!
//! - `profile.settings {set}` is one API Undo step holding the settings before and after.
//! - Mode edits are Manage Modes' own steps (`undo {scope: modes}`); a rename or delete is
//!   carried into the API journal's steps ([`Journal::follow_mode`], [`Journal::forget_mode`]).
//! - `scripts.set` `set`, `add` and `rename` are API Undo steps (S111), played back through the
//!   Scripts list ([`Replay`]); `remove` is not (the answer says so). `add` runs the file's
//!   top-level code, `remove` drops the script's saved values: both need `confirm: true` (2a).
//!   Like every write, they are refused while an action pane has edits not applied.
//! - `scripts.list {wait_started}` waits on the API's thread in short steps and reads on the
//!   main thread (M10): the window thread never waits for a script to start.

use std::time::Duration;

use gremlin_core::profile_model::modes::clean_mode_name;
use gremlin_core::profile_model::{Settings, LAST_ACTIVE};
use gremlin_core::script_list::{Class, Handle, ScriptView, Value as ScriptValue};

use super::*;
use crate::api_journal::Replay;

/// How long `scripts.list {wait_started}` waits for scripts that are still starting.
const START_WAIT: Duration = Duration::from_secs(5);
/// One step of that wait: the API's thread looks again at the call's time left after each.
const START_STEP: Duration = Duration::from_millis(100);

pub(super) fn register(api: &Arc<ControlApi>, world: &Arc<World>) {
    let reg = |name: &str,
               spec: CallSpec,
               f: fn(&World, &Map<String, Value>) -> Result<Value, CallError>| {
        let w = Arc::clone(world);
        api.register(name, spec.main_thread(), Arc::new(move |args| f(&w, args)));
    };
    reg(
        "profile.settings",
        CallSpec::new("The open profile's settings (Startup Mode, macro delay, vJoy as input, vJoy initial values); {set: {...}} changes them as one API Undo step.")
            .arg(
                "set",
                Arg::new(ArgType::Object).help("Any of startup_mode (a mode or Last Active), macro_delay (seconds, or null to follow Options), vjoy_as_input {\"1\": true}, vjoy_initial_values {\"1\": {\"1\": 0.5}} (-1..1)."),
            ),
        profile_settings,
    );
    // Not a main-thread call: the wait stays on the API's thread, the read hops to the main
    // thread (M10). It holds no one-call lock while it waits.
    let w = Arc::clone(world);
    let weak = Arc::downgrade(api);
    api.register(
        "scripts.list",
        CallSpec::new("The open profile's scripts and their variables.")
            .arg(
                "wait_started",
                Arg::new(ArgType::Bool)
                    .help("Wait (up to 5 s) for scripts that are still starting."),
            )
            .waits()
            .reads(),
        Arc::new(move |args| scripts_list(&weak, &w, args)),
    );
    reg(
        "scripts.set",
        CallSpec::new("Sets script variables {script, set: {name: value}}, renames a script {script, rename}, or one of add {path} (runs the file's top-level code), remove {path, name}; add and remove need confirm: true. set, rename and add are API Undo steps; remove is not.")
            .arg(
                "script",
                Arg::new(ArgType::Any).help("For set: the script's index, or {path, name}."),
            )
            .arg(
                "set",
                Arg::new(ArgType::Object).help("{variable name: value}: bool, int, float, string, mode or selection variables."),
            )
            .arg(
                "rename",
                Arg::new(ArgType::Str).help("The script's new name (script names it)."),
            )
            .arg("add", Arg::new(ArgType::Str).help("A script file's full path."))
            .arg(
                "remove",
                Arg::new(ArgType::Object).help("{path, name} of the script to remove."),
            )
            .arg("confirm", Arg::new(ArgType::Bool).help("Needed by add and remove.")),
        scripts_set,
    );
    reg(
        "modes.add",
        CallSpec::new("Adds a mode {name, parent?}; Undo with scope modes takes it back (two steps with a parent).")
            .arg("name", Arg::new(ArgType::Str).required().help("The new mode's name."))
            .arg("parent", Arg::new(ArgType::Str).help("The mode it goes under (default: the top).")),
        modes_add,
    );
    reg(
        "modes.rename",
        CallSpec::new("Renames a mode {mode, name}; Change Mode actions, scripts, the Startup Mode and the Run's mode follow.")
            .arg("mode", Arg::new(ArgType::Str).required().help("The mode's name now."))
            .arg("name", Arg::new(ArgType::Str).required().help("Its new name.")),
        modes_rename,
    );
    reg(
        "modes.remove",
        CallSpec::new("Removes a mode {mode}; its bindings go with it (Undo with scope modes brings them back); needs confirm: true when it has bindings or is the Startup Mode.")
            .arg("mode", Arg::new(ArgType::Str).required().help("The mode's name."))
            .arg("confirm", Arg::new(ArgType::Bool).help("true to remove a mode that has bindings.")),
        modes_remove,
    );
}

// ---- profile.settings --------------------------------------------------------------------

/// The settings as the call answers them.
fn settings_json(
    options: f64,
    mut devices: Vec<(i64, Vec<i64>)>,
    settings: &Settings,
    modes: &[String],
) -> Value {
    devices.sort_by_key(|d| d.0);
    let initial: Map<String, Value> = settings
        .vjoy_initial_values
        .iter()
        .map(|(vid, axes)| {
            let axes: Map<String, Value> = axes
                .iter()
                .map(|(a, v)| (a.to_string(), json!(v)))
                .collect();
            (vid.to_string(), Value::Object(axes))
        })
        .collect();
    json!({
        "startup_mode": settings.startup_mode,
        "startup_modes": std::iter::once(LAST_ACTIVE.to_owned()).chain(modes.iter().cloned()).collect::<Vec<_>>(),
        "macro_delay": settings.effective_macro_delay(options),
        "macro_delay_from_options": settings.macro_default_delay.is_none(),
        "options_macro_delay": options,
        "vjoy_as_input": settings.vjoy_inputs(),
        "vjoy_initial_values": initial,
        "vjoy_devices": devices.iter().map(|(v, axes)| json!({"vjoy": v, "axes": axes})).collect::<Vec<_>>(),
    })
}

pub(super) fn settings_now(w: &World) -> Result<Value, CallError> {
    // The program's answers are asked with the profile let go.
    let (options, devices) = ((w.options_macro_delay)(), (w.vjoy_axes)());
    with_model(w, |m| {
        Ok(settings_json(
            options,
            devices,
            m.settings(),
            &m.mode_names(),
        ))
    })
}

fn id_of(text: &str, what: &str) -> Result<i64, CallError> {
    text.trim()
        .parse()
        .map_err(|_| bad(format!("{what} '{text}' is not a whole number.")))
}

/// What `set` asks, applied to a copy of the settings (nothing is stored before every part is
/// checked). Returns what was clamped.
fn apply_set(
    devices: &[(i64, Vec<i64>)],
    model: &ProfileModel,
    set: &Map<String, Value>,
    after: &mut Settings,
) -> Result<Vec<String>, CallError> {
    let mut clamped = Vec::new();
    for (key, value) in set {
        match key.as_str() {
            "startup_mode" => {
                let name = value
                    .as_str()
                    .ok_or_else(|| bad("startup_mode is a mode's name or Last Active."))?;
                if name != LAST_ACTIVE && !model.mode_exists(name) {
                    return Err(bad(format!(
                        "'{name}' is not a mode of the profile; use Last Active or one of: {}.",
                        model.mode_names().join(", ")
                    )));
                }
                name.clone_into(&mut after.startup_mode);
            }
            "macro_delay" => {
                after.macro_default_delay = match value {
                    Value::Null => None,
                    other => {
                        let seconds = other
                            .as_f64()
                            .filter(|s| s.is_finite() && *s >= 0.0)
                            .ok_or_else(|| {
                                bad("macro_delay is seconds, 0 or more, or null to follow Options.")
                            })?;
                        Some(seconds)
                    }
                };
            }
            "vjoy_as_input" => {
                let map = value
                    .as_object()
                    .ok_or_else(|| bad("vjoy_as_input is {\"<vJoy id>\": true or false}."))?;
                for (id, on) in map {
                    let vid = id_of(id, "The vJoy id")?;
                    let on = on
                        .as_bool()
                        .ok_or_else(|| bad("vjoy_as_input takes true or false."))?;
                    if !devices.iter().any(|d| d.0 == vid) {
                        return Err(bad(format!("This PC has no vJoy device {vid}.")));
                    }
                    if after.is_vjoy_input(vid) != on {
                        after.set_vjoy_as_input(vid, on);
                    }
                }
            }
            "vjoy_initial_values" => {
                let map = value.as_object().ok_or_else(|| {
                    bad("vjoy_initial_values is {\"<vJoy id>\": {\"<axis id>\": -1..1}}.")
                })?;
                for (id, axes) in map {
                    let vid = id_of(id, "The vJoy id")?;
                    let axes = axes
                        .as_object()
                        .ok_or_else(|| bad("Each vJoy device takes {\"<axis id>\": value}."))?;
                    let Some((_, known)) = devices.iter().find(|d| d.0 == vid) else {
                        return Err(bad(format!("This PC has no vJoy device {vid}.")));
                    };
                    for (axis, number) in axes {
                        let aid = id_of(axis, "The axis id")?;
                        if !known.contains(&aid) {
                            return Err(bad(format!("vJoy device {vid} has no axis {aid}.")));
                        }
                        let wanted = number
                            .as_f64()
                            .ok_or_else(|| bad("An initial value is a number from -1 to 1."))?;
                        let stored = wanted.clamp(-1.0, 1.0);
                        if stored.to_bits() != wanted.to_bits() {
                            clamped.push(format!("vJoy {vid} axis {aid}: {wanted} stored as {stored}"));
                        }
                        if after.initial_vjoy_axis_value(vid, aid).to_bits() != stored.to_bits() {
                            after.set_initial_vjoy_axis_value(vid, aid, stored);
                        }
                    }
                }
            }
            other => {
                return Err(bad(format!(
                    "'{other}' is not a setting; use startup_mode, macro_delay, vjoy_as_input, vjoy_initial_values."
                )))
            }
        }
    }
    Ok(clamped)
}

/// The names of what differs, for the step's text.
fn changed_names(before: &Settings, after: &Settings) -> Vec<&'static str> {
    let mut names = Vec::new();
    if before.startup_mode != after.startup_mode {
        names.push("Startup Mode");
    }
    if before.macro_default_delay != after.macro_default_delay {
        names.push("macro delay");
    }
    if before.vjoy_inputs() != after.vjoy_inputs() {
        names.push("vJoy as input");
    }
    if before.vjoy_initial_values != after.vjoy_initial_values {
        names.push("vJoy initial values");
    }
    names
}

/// `profile.settings`: no `set` reads; `set` changes (refused while a Run goes, the owner
/// itself would do nothing).
fn profile_settings(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let Some(set) = args.get("set") else {
        return settings_now(w);
    };
    let set = set
        .as_object()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("set is an object with at least one setting."))?;
    pane_check(w)?;
    follow_profile(w);
    let devices = (w.vjoy_axes)();
    let (step, clamped) = with_model(w, |model| {
        edit_check(model, &[])?;
        let before = model.settings().clone();
        let mut after = before.clone();
        let clamped = apply_set(&devices, model, set, &mut after)?;
        if after == before {
            return Ok((None, clamped));
        }
        model.edit_settings(|s| *s = after.clone());
        if model.settings() != &after {
            return Err(CallError::failed("The settings were not changed."));
        }
        let text = format!(
            "Change the profile's settings ({})",
            changed_names(&before, &after).join(", ")
        );
        Ok((
            Some(Step {
                profile: model.id(),
                text,
                inputs: Vec::new(),
                settings: Some((before, after)),
                replay: None,
            }),
            clamped,
        ))
    })?;
    let changed = step.is_some();
    let text = step.map(|s| finish_step(w, s));
    let mut answer = settings_now(w)?;
    answer["changed"] = json!(changed);
    answer["clamped"] = json!(clamped);
    answer["undo"] = json!(changed);
    answer["text"] = json!(text);
    Ok(answer)
}

// ---- scripts -----------------------------------------------------------------------------

fn the_list(w: &World) -> Result<gremlin_core::script_list::ScriptList, CallError> {
    (w.scripts)().ok_or_else(|| not_ready("The Scripts list isn't available."))
}

fn script_value_json(value: &ScriptValue) -> Value {
    match value {
        ScriptValue::Bool(b) => json!(b),
        ScriptValue::Int(i) => json!(i),
        ScriptValue::Float(f) => json!(f),
        ScriptValue::Text(t) => json!(t),
    }
}

/// A Python-side failure as the API says it.
fn py_fail(e: &gremlin_core::script_list::PyFail) -> CallError {
    bad(format!("{}: {}", e.class, e.text))
}

fn variable_json(list: &gremlin_core::script_list::ScriptList, handle: Handle) -> Value {
    let class = list.class(handle);
    let (description, name, tag, optional) = list
        .info(handle)
        .unwrap_or_else(|_| (String::new(), String::new(), "", false));
    let value = list.value(handle).ok().map(|v| script_value_json(&v));
    let mut out = json!({
        "name": name,
        "description": description,
        "type": tag,
        "value": value,
        "valid": list.is_valid(handle).unwrap_or(false),
        "optional": optional,
        "settable": class.is_some_and(settable),
    });
    if let Ok((min, max)) = list.range(handle) {
        out["range"] = json!([min, max]);
    }
    if let Ok(options) = list.options(handle) {
        out["options"] = json!(options);
    }
    out
}

/// The kinds `scripts.set` can set: no picker needed.
fn settable(class: Class) -> bool {
    matches!(
        class,
        Class::Bool | Class::Float | Class::Int | Class::Mode | Class::Selection | Class::String
    )
}

fn script_json(
    list: &gremlin_core::script_list::ScriptList,
    index: usize,
    view: &ScriptView,
) -> Value {
    json!({
        "index": index,
        "name": view.name,
        "path": view.path,
        "starting": view.starting,
        "load_error": view.load_error,
        "ok": !view.starting && view.load_error.is_empty(),
        "variables": view.variables.iter().map(|h| variable_json(list, *h)).collect::<Vec<_>>(),
    })
}

/// The scripts as `scripts.list` and `profile.get {part: scripts}` answer them (main thread).
pub(super) fn scripts_now(w: &World) -> Result<Value, CallError> {
    let list = the_list(w)?;
    with_model(w, |_| Ok(()))?;
    let scripts: Vec<Value> = (0..list.script_count())
        .filter_map(|i| list.script(i).map(|v| script_json(&list, i, &v)))
        .collect();
    Ok(json!({"count": scripts.len(), "scripts": scripts}))
}

/// `scripts.list` (on the API's thread): `wait_started` waits here in short steps, within
/// [`START_WAIT`] and the call's time left; the read is one hop to the main thread.
fn scripts_list(
    api: &Weak<ControlApi>,
    w: &Arc<World>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api
        .upgrade()
        .ok_or_else(|| not_ready("The control API is closing."))?;
    if flag(args, "wait_started") {
        let list = the_list(w)?;
        let clock = api.clock();
        let start = clock.monotonic();
        let wait = api.time_left(START_WAIT).min(START_WAIT);
        while clock.monotonic().saturating_sub(start) < wait {
            if list.wait_started(START_STEP) {
                break;
            }
        }
    }
    let world = Arc::clone(w);
    let read: gremlin_core::control::Handler = Arc::new(move |_| scripts_now(&world));
    api.on_main("scripts.list", read, Map::new(), api.time_left(START_WAIT))
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| p.replace('/', "\\").to_lowercase();
    norm(a) == norm(b)
}

/// The script a `script` / `remove` argument names: a row number, or {path, name}.
fn find_script(
    list: &gremlin_core::script_list::ScriptList,
    spec: &Value,
) -> Result<(usize, ScriptView), CallError> {
    let rows: Vec<(usize, ScriptView)> = (0..list.script_count())
        .filter_map(|i| list.script(i).map(|v| (i, v)))
        .collect();
    if let Some(index) = spec.as_u64() {
        return rows
            .into_iter()
            .find(|(i, _)| *i as u64 == index)
            .ok_or_else(|| not_found(format!("The profile has no script number {index}.")));
    }
    let path = spec["path"]
        .as_str()
        .ok_or_else(|| bad("Name the script by its index, or {path, name}."))?;
    let mut hits: Vec<(usize, ScriptView)> = rows
        .into_iter()
        .filter(|(_, v)| same_path(&v.path, path))
        .collect();
    if let Some(name) = spec["name"].as_str() {
        hits.retain(|(_, v)| v.name == name);
    }
    match hits.len() {
        0 => Err(not_found(format!(
            "The profile has no script '{path}' with that name."
        ))),
        1 => Ok(hits.remove(0)),
        _ => Err(bad(format!(
            "'{path}' is in the profile more than once: add the script's name."
        ))),
    }
}

/// `scripts.set` needs a profile that isn't running (the owner would answer "ok" and do
/// nothing) and no action pane with edits not applied (S58 (4), S111). The profile's id.
fn scripts_edit_check(w: &World) -> Result<u64, CallError> {
    pane_check(w)?;
    with_model(w, |m| {
        if m.edits_locked() {
            return Err(not_ready(RUNNING));
        }
        Ok(m.id())
    })
}

/// The script with this file and name now (handles change when a script starts again).
fn script_named(
    list: &gremlin_core::script_list::ScriptList,
    path: &str,
    name: &str,
) -> Result<ScriptView, String> {
    (0..list.script_count())
        .filter_map(|i| list.script(i))
        .find(|v| same_path(&v.path, path) && v.name == name)
        .ok_or_else(|| format!("The script '{name}' isn't in the profile any more."))
}

/// A journal step of a script change, played back through the Scripts list.
fn script_step(
    w: &World,
    profile: u64,
    text: String,
    replay: impl Fn(bool) -> Result<(), String> + Send + Sync + 'static,
) -> String {
    follow_profile(w);
    finish_step(
        w,
        Step {
            profile,
            text,
            inputs: Vec::new(),
            settings: None,
            replay: Some(Replay(Arc::new(replay))),
        },
    )
}

/// A JSON value for a variable of `class`; the reason when it doesn't fit.
fn script_value_of(
    class: Class,
    value: &Value,
    name: &str,
    options: &[String],
    modes: &[String],
) -> Result<ScriptValue, CallError> {
    let wrong = |what: &str| bad(format!("The variable '{name}' needs {what}."));
    match class {
        Class::Bool => value.as_bool().map(ScriptValue::Bool).ok_or_else(|| wrong("true or false")),
        Class::Int => value.as_i64().map(ScriptValue::Int).ok_or_else(|| wrong("a whole number")),
        Class::Float => value.as_f64().map(ScriptValue::Float).ok_or_else(|| wrong("a number")),
        Class::String => value
            .as_str()
            .map(|t| ScriptValue::Text(t.to_owned()))
            .ok_or_else(|| wrong("a text")),
        Class::Mode => {
            let mode = value.as_str().ok_or_else(|| wrong("a mode's name"))?;
            if !modes.iter().any(|m| m == mode) {
                return Err(bad(format!(
                    "The profile has no mode '{mode}'; it has: {}.",
                    modes.join(", ")
                )));
            }
            Ok(ScriptValue::Text(mode.to_owned()))
        }
        Class::Selection => {
            let option = value.as_str().ok_or_else(|| wrong("one of its options"))?;
            if !options.iter().any(|o| o == option) {
                return Err(bad(format!(
                    "'{option}' is not an option of '{name}': {}.",
                    options.join(", ")
                )));
            }
            Ok(ScriptValue::Text(option.to_owned()))
        }
        other => Err(bad(format!(
            "The variable '{name}' is a {} variable, which needs a picker; scripts.set can set bool, int, float, string, mode and selection variables.",
            other.tag()
        ))),
    }
}

fn need_confirm(args: &Map<String, Value>, what: &str) -> Result<(), CallError> {
    if flag(args, "confirm") {
        return Ok(());
    }
    Err(CallError::new(
        format!("{what}; it needs confirm: true."),
        Code::Refused,
    ))
}

/// `scripts.set`.
fn scripts_set(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let given = ["set", "add", "remove", "rename"]
        .iter()
        .filter(|k| args.contains_key(**k))
        .count();
    if given != 1 {
        return Err(bad("Give exactly one of set, add, remove, rename."));
    }
    let list = the_list(w)?;
    if let Some(path) = args.get("add") {
        return scripts_add(w, &list, args, path.as_str().unwrap_or_default());
    }
    if let Some(spec) = args.get("remove") {
        return scripts_remove(w, &list, args, spec);
    }
    if let Some(name) = args.get("rename") {
        return scripts_rename(w, &list, args, name.as_str().unwrap_or_default());
    }
    let set = args
        .get("set")
        .and_then(Value::as_object)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("set is an object {variable name: value}."))?;
    let spec = args
        .get("script")
        .ok_or_else(|| bad("Name the script: script: <index> or {path, name}."))?;
    let profile = scripts_edit_check(w)?;
    let (_, view) = find_script(&list, spec)?;
    if view.starting {
        return Err(not_ready(
            "The script is still starting; read scripts.list {wait_started: true} first.",
        ));
    }
    if !view.load_error.is_empty() {
        return Err(CallError::new(
            format!("The script didn't load: {}", view.load_error),
            Code::Refused,
        ));
    }
    let modes = with_model(w, |m| Ok(m.mode_names()))?;
    // Every value is checked before any is stored.
    let mut plan: Vec<(Handle, String, ScriptValue)> = Vec::new();
    for (name, value) in set {
        let handle = view
            .variables
            .iter()
            .copied()
            .find(|h| list.info(*h).is_ok_and(|i| i.1 == *name))
            .ok_or_else(|| {
                let known: Vec<String> = view
                    .variables
                    .iter()
                    .filter_map(|h| list.info(*h).ok().map(|i| i.1))
                    .collect();
                not_found(format!(
                    "The script has no variable '{name}'; it has: {}.",
                    known.join(", ")
                ))
            })?;
        let class = list
            .class(handle)
            .ok_or_else(|| not_found(format!("The variable '{name}' is gone.")))?;
        let options = list.options(handle).unwrap_or_default();
        plan.push((
            handle,
            name.clone(),
            script_value_of(class, value, name, &options, &modes)?,
        ));
    }
    let mut changed: Vec<Value> = Vec::new();
    let mut done: Vec<(Handle, Option<ScriptValue>)> = Vec::new();
    // (variable, before, after) for the journal step.
    let mut kept: Vec<(String, Option<ScriptValue>, Option<ScriptValue>)> = Vec::new();
    for (handle, name, value) in plan {
        let before = list.value(handle).ok();
        if let Err(e) = list.set_value(handle, value) {
            // Put back what this call stored already.
            for (h, old) in done.into_iter().rev() {
                if let Some(old) = old {
                    let _ = list.set_value(h, old);
                }
            }
            return Err(py_fail(&e));
        }
        let after = list.value(handle).ok();
        changed.push(json!({
            "name": name,
            "before": before.as_ref().map(script_value_json),
            "after": after.as_ref().map(script_value_json),
        }));
        kept.push((name, before.clone(), after));
        done.push((handle, before));
    }
    let (path, script) = (view.path.clone(), view.name.clone());
    let player = list.clone();
    let text = script_step(
        w,
        profile,
        format!("Set the variables of the script '{}'", view.name),
        move |back| {
            let now = script_named(&player, &path, &script)?;
            let order: Box<dyn Iterator<Item = _>> = if back {
                Box::new(kept.iter().rev())
            } else {
                Box::new(kept.iter())
            };
            for (name, before, after) in order {
                let Some(value) = (if back { before } else { after }).clone() else {
                    continue;
                };
                let handle = now
                    .variables
                    .iter()
                    .copied()
                    .find(|h| player.info(*h).is_ok_and(|i| i.1 == *name))
                    .ok_or_else(|| format!("The script has no variable '{name}' any more."))?;
                player
                    .set_value(handle, value)
                    .map_err(|e| format!("{}: {}", e.class, e.text))?;
            }
            Ok(())
        },
    );
    ::log::info!(target: "system", "API: script '{}' variables set", view.name);
    Ok(json!({
        "ok": true,
        "script": {"path": view.path, "name": view.name},
        "changed": changed,
        "undo": true,
        "text": text,
    }))
}

/// `scripts.set {script, rename}`: through the Scripts list's own rename; a name another
/// script of the same file has is `refused` (the owner would keep the old name silently).
fn scripts_rename(
    w: &World,
    list: &gremlin_core::script_list::ScriptList,
    args: &Map<String, Value>,
    new: &str,
) -> Result<Value, CallError> {
    let new = new.trim().to_owned();
    if new.is_empty() {
        return Err(bad("rename is the script's new name."));
    }
    let spec = args
        .get("script")
        .ok_or_else(|| bad("Name the script: script: <index> or {path, name}."))?;
    let profile = scripts_edit_check(w)?;
    let (_, view) = find_script(list, spec)?;
    if view.name == new {
        return Err(bad(format!("The script is called '{new}' already.")));
    }
    if script_named(list, &view.path, &new).is_ok() {
        return Err(CallError::new(
            format!("Another script of '{}' is called '{new}'.", view.path),
            Code::Refused,
        ));
    }
    list.rename_script(&view.path, &view.name, &new)
        .map_err(|e| py_fail(&e))?;
    if script_named(list, &view.path, &new).is_err() {
        return Err(CallError::failed("The script was not renamed."));
    }
    let (path, old) = (view.path.clone(), view.name.clone());
    let (player, renamed) = (list.clone(), new.clone());
    let text = script_step(
        w,
        profile,
        format!("Rename the script '{old}' to '{new}'"),
        move |back| {
            let (from, to) = if back {
                (&renamed, &old)
            } else {
                (&old, &renamed)
            };
            player
                .rename_script(&path, from, to)
                .map_err(|e| format!("{}: {}", e.class, e.text))?;
            script_named(&player, &path, to).map(|_| ())
        },
    );
    ::log::info!(target: "system", "API: script '{}' renamed '{new}'", view.name);
    Ok(json!({
        "ok": true,
        "script": {"path": view.path, "name": new, "old": view.name},
        "undo": true,
        "text": text,
    }))
}

fn scripts_add(
    w: &World,
    list: &gremlin_core::script_list::ScriptList,
    args: &Map<String, Value>,
    path: &str,
) -> Result<Value, CallError> {
    if path.is_empty() {
        return Err(bad("add is a script file's full path."));
    }
    need_confirm(
        args,
        "scripts.set add runs the file's top-level code now (as the Scripts page's Add Script does)",
    )?;
    if !Path::new(path).is_file() {
        return Err(not_found(format!("There is no script file '{path}'.")));
    }
    let profile = scripts_edit_check(w)?;
    let before = script_names(list);
    list.add_script(path).map_err(|e| py_fail(&e))?;
    let added = script_names(list).into_iter().find(|n| !before.contains(n));
    let Some((added_path, added_name)) = added else {
        return Err(CallError::failed("The script was not added."));
    };
    // Undo removes it; Redo adds the file again (its code runs again, as the confirmed add
    // did) under the same name.
    let (player, file, name) = (list.clone(), added_path.clone(), added_name.clone());
    let text = script_step(
        w,
        profile,
        format!("Add the script '{added_name}'"),
        move |back| {
            let fail = |e: gremlin_core::script_list::PyFail| format!("{}: {}", e.class, e.text);
            if back {
                script_named(&player, &file, &name)?;
                return player.remove_script(&file, &name).map_err(fail);
            }
            let had = script_names(&player);
            player.add_script(&file).map_err(fail)?;
            let (_, made) = script_names(&player)
                .into_iter()
                .find(|n| !had.contains(n))
                .ok_or_else(|| "The script was not added.".to_owned())?;
            if made != name {
                player.rename_script(&file, &made, &name).map_err(fail)?;
            }
            Ok(())
        },
    );
    ::log::info!(target: "system", "API: script '{added_name}' added from {added_path}");
    Ok(json!({
        "ok": true,
        "added": {"path": added_path, "name": added_name},
        "starting": true,
        "undo": true,
        "text": text,
    }))
}

/// Every script as (file, name).
fn script_names(list: &gremlin_core::script_list::ScriptList) -> Vec<(String, String)> {
    (0..list.script_count())
        .filter_map(|i| list.script(i).map(|v| (v.path, v.name)))
        .collect()
}

fn scripts_remove(
    w: &World,
    list: &gremlin_core::script_list::ScriptList,
    args: &Map<String, Value>,
    spec: &Value,
) -> Result<Value, CallError> {
    let (_, view) = find_script(list, spec)?;
    need_confirm(
        args,
        &format!(
            "Removing the script '{}' drops its saved variable values",
            view.name
        ),
    )?;
    scripts_edit_check(w)?;
    list.remove_script(&view.path, &view.name)
        .map_err(|e| py_fail(&e))?;
    // Not journalled (S111): a removal has no Undo, and the answer says so.
    w.open.announce();
    ::log::info!(target: "system", "API: script '{}' removed", view.name);
    Ok(json!({
        "ok": true,
        "removed": {"path": view.path, "name": view.name},
        "undo": false,
    }))
}

// ---- modes -------------------------------------------------------------------------------

/// Edits of modes are refused while a Run goes (the owner would stay silent).
fn modes_check(w: &World) -> Result<(), CallError> {
    pane_check(w)?;
    with_model(w, |m| {
        if m.edits_locked() {
            return Err(not_ready(RUNNING));
        }
        Ok(())
    })
}

/// A failed edit as the API says it.
fn mode_failure(reason: String) -> CallError {
    if reason == RUNNING || reason == NO_PROFILE {
        not_ready(&reason)
    } else {
        CallError::failed(reason)
    }
}

fn unknown_mode(model: &ProfileModel, name: &str) -> CallError {
    not_found(format!(
        "The profile has no mode '{name}'; it has: {}.",
        model.mode_names().join(", ")
    ))
}

/// `modes.add`.
fn modes_add(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let name = clean_mode_name(text_arg(args, "name").unwrap_or_default());
    if name.is_empty() {
        return Err(bad("A mode needs a name."));
    }
    let parent = text_arg(args, "parent")
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    modes_check(w)?;
    with_model(w, |m| {
        if m.name_taken(&name, "") {
            return Err(bad(format!("A mode named '{name}' is there already.")));
        }
        match &parent {
            Some(p) if !m.mode_exists(p) => Err(unknown_mode(m, p)),
            _ => Ok(()),
        }
    })?;
    if let Err(reason) = (w.modes_edit)(ModeOp::Add {
        name: name.clone(),
        parent: parent.clone(),
    }) {
        // The mode was made but its parent couldn't be set: the add is taken back (its one
        // Manage Modes step), so a failed call leaves nothing behind.
        let made = with_model(w, |m| Ok(m.mode_exists(&name))).unwrap_or(false);
        if made {
            if let Err(why) = (w.modes_replay)(true) {
                ::log::warn!(target: "system", "API: the mode '{name}' couldn't be taken back: {why}");
            }
        }
        return Err(mode_failure(reason));
    }
    let modes = with_model(w, |m| {
        if !m.mode_exists(&name) {
            return Err(CallError::failed("The mode was not added."));
        }
        Ok(m.mode_names())
    })?;
    ::log::info!(target: "system", "API: mode '{name}' added");
    Ok(json!({
        "ok": true,
        "name": name,
        "parent": parent,
        "modes": modes,
        "undo": "undo {scope: modes}",
    }))
}

/// `modes.rename`.
fn modes_rename(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let old = text_arg(args, "mode").unwrap_or_default().to_owned();
    let new = clean_mode_name(text_arg(args, "name").unwrap_or_default());
    if new.is_empty() {
        return Err(bad("A mode needs a name."));
    }
    modes_check(w)?;
    with_model(w, |m| {
        if !m.mode_exists(&old) {
            return Err(unknown_mode(m, &old));
        }
        if old == new {
            return Err(bad(format!("The mode is called '{old}' already.")));
        }
        if m.name_taken(&new, &old) {
            return Err(bad(format!("A mode named '{new}' is there already.")));
        }
        Ok(())
    })?;
    (w.modes_edit)(ModeOp::Rename {
        old: old.clone(),
        new: new.clone(),
    })
    .map_err(mode_failure)?;
    let modes = with_model(w, |m| {
        if !m.mode_exists(&new) {
            return Err(CallError::failed("The mode was not renamed."));
        }
        Ok(m.mode_names())
    })?;
    // The API's own steps that name the mode follow it.
    w.journal.follow_mode(&old, &new);
    ::log::info!(target: "system", "API: mode '{old}' renamed '{new}'");
    Ok(json!({"ok": true, "old": old, "new": new, "modes": modes, "undo": "undo {scope: modes}"}))
}

/// `modes.remove`.
fn modes_remove(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let name = text_arg(args, "mode").unwrap_or_default().to_owned();
    modes_check(w)?;
    let (bindings, startup, children) = with_model(w, |m| {
        if !m.mode_exists(&name) {
            return Err(unknown_mode(m, &name));
        }
        if m.mode_names().len() <= 1 {
            return Err(CallError::new(
                "A profile needs at least one mode.",
                Code::Refused,
            ));
        }
        let children: Vec<String> = m
            .mode_list()
            .iter()
            .filter(|x| x.parent.as_deref() == Some(name.as_str()))
            .map(|x| x.name.clone())
            .collect();
        Ok((
            m.bindings_in_mode(&name),
            m.settings().startup_mode == name,
            children,
        ))
    })?;
    if (bindings > 0 || startup) && !flag(args, "confirm") {
        let why = if bindings > 0 {
            format!("holds {bindings} bindings, which go with it")
        } else {
            "is the Startup Mode (it becomes Last Active)".to_owned()
        };
        return Err(CallError::new(
            format!("The mode '{name}' {why}; modes.remove needs confirm: true (undo with scope modes brings it back)."),
            Code::Refused,
        ));
    }
    (w.modes_edit)(ModeOp::Remove { name: name.clone() }).map_err(mode_failure)?;
    let modes = with_model(w, |m| {
        if m.mode_exists(&name) {
            return Err(CallError::failed("The mode was not removed."));
        }
        Ok(m.mode_names())
    })?;
    // Steps that touched the mode's inputs can't be played any more.
    w.journal.forget_mode(&name);
    ::log::info!(target: "system", "API: mode '{name}' removed ({bindings} bindings)");
    Ok(json!({
        "ok": true,
        "removed": name,
        "bindings_lost": bindings,
        "children_moved": children,
        "modes": modes,
        "undo": "undo {scope: modes}",
    }))
}
