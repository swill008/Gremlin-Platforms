// SPDX-License-Identifier: GPL-3.0-only

//! `library.list`, `library.get`, `library.apply` and (batch 2) `library.save`, `library.copy`
//! and `library.swap`: the Device Library window's own backend calls (`devices`, `contents`,
//! `edited`, `inputs`, `plan_active`, `make_active`, `save_configuration`, `keep`, `plan_copy`,
//! `copy`, `plan_swap`, `swap`), so the answers have the window's JSON shapes (spec page 10).
//! All run on the main thread. Copy and Swap are previews unless `confirm: true`, and are
//! refused while a profile runs (10 S71); the Library's own Undo puts them back. Save has no
//! Undo in the Library (10 S41): a configuration is taken away in the Library window.

use std::sync::Arc;

use gremlin_core::control::{
    Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler, LONG_TIMEOUT,
};
use serde_json::{json, Map, Value};

use super::{bad_args, flag, not_ready, str_arg, LibraryPort, Parts};

/// Why nothing is changed while a Run is going (`library_copy::RUNNING`, 10 S71).
const RUNNING_TEXT: &str = "The profile is running.";
/// The longest name a configuration keeps (10 S75).
const NAME_LIMIT: usize = 40;

fn port(p: &Parts) -> Result<&dyn LibraryPort, CallError> {
    p.library.as_deref().ok_or_else(not_ready)
}

fn ask(port: &dyn LibraryPort, method: &str, args: Vec<Value>) -> Result<Value, CallError> {
    let answer = port.call(method, args).map_err(CallError::failed)?;
    if answer.get("ok") == Some(&Value::Bool(false)) {
        let text = answer
            .get("error")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .unwrap_or("The Device Library couldn't do that.");
        return Err(CallError::failed(text));
    }
    Ok(answer)
}

pub(super) fn library_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    let mut devices = ask(port, "devices", vec![])?;
    let search = str_arg(args, "search").trim();
    if !search.is_empty() {
        let keys = ask(port, "search", vec![json!(search)])?;
        if let (Some(list), Some(keys)) = (devices.as_array_mut(), keys.as_array()) {
            list.retain(|d| keys.iter().any(|k| k == &d["key"]));
        }
    }
    // Each configuration says whether it is the device's active one.
    if let Some(list) = devices.as_array_mut() {
        for device in list {
            let active = device["active"].as_str().unwrap_or_default().to_owned();
            if let Some(setups) = device["setups"].as_array_mut() {
                for setup in setups {
                    let is = !active.is_empty() && setup["key"].as_str() == Some(active.as_str());
                    setup["active"] = json!(is);
                }
            }
        }
    }
    let settings = ask(port, "settings", vec![])?;
    let bytes = ask(port, "size_bytes", vec![])?;
    Ok(json!({
        "devices": devices,
        "folder": settings["folder"],
        "keep": settings["keep"],
        "bytes": bytes,
    }))
}

pub(super) fn library_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    let key = str_arg(args, "key");
    let part = args
        .get("part")
        .and_then(Value::as_str)
        .unwrap_or("contents");
    match part {
        "contents" | "edited" | "inputs" => ask(port, part, vec![json!(key)]),
        _ => {
            let choices = args.get("choices").cloned().unwrap_or_else(|| json!({}));
            ask(port, "plan_active", vec![json!(key), choices])
        }
    }
}

pub(super) fn library_apply(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    if !flag(args, "confirm") {
        return Err(CallError::new(
            "library.apply changes the stick's configuration and the open profile; it needs confirm: true.",
            Code::Refused,
        ));
    }
    if p.state.as_ref().is_some_and(|s| s.run_active()) {
        return Err(CallError::new(
            "The profile is running. Stop it first.",
            Code::NotReady,
        ));
    }
    let key = str_arg(args, "key");
    let choices = args.get("choices").cloned().unwrap_or_else(|| json!({}));
    let plan = ask(port, "plan_active", vec![json!(key), choices.clone()])?;
    let edits = str_arg(args, "edits");
    if !plan["edited"].is_null() && edits.is_empty() {
        return Err(bad_args(
            "This stick was edited since its configuration was saved. Give edits: new, replace or drop.",
        ));
    }
    let done = gremlin_core::history::made_by("api", || {
        ask(port, "make_active", vec![json!(key), choices, json!(edits)])
    })?;
    let mut out = done.as_object().cloned().unwrap_or_default();
    out.insert("plan".into(), plan);
    out.insert(
        "undo".into(),
        json!("The Library's Undo (undo with scope library) puts it back."),
    );
    Ok(Value::Object(out))
}

// --- batch 2: save, copy, swap -----------------------------------------------------------------

/// Adds `library.save`, `library.copy` and `library.swap` (called by `info_calls::register`).
pub(super) fn register_more(api: &ControlApi, parts: &Arc<Parts>) {
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(parts);
        let handler: Handler = Arc::new(move |args| work(&parts, args));
        api.register(name, spec.main_thread(), handler);
    };
    let list = |help: &str| Arg::new(ArgType::List).help(help);
    add(
        "library.save",
        CallSpec::new(
            "Saves a stick's configuration to the Library {device, name?, description?, profile?} or keeps an autosaved one {keep: true, key, name?, description?}. Adds data only; it has no Undo (delete it in the Library window).",
        )
        .timeout(LONG_TIMEOUT)
        .arg("device", Arg::new(ArgType::Str).help("The device's key, from library.list."))
        .arg("key", Arg::new(ArgType::Str).help("With keep: the autosaved configuration's key."))
        .arg("keep", Arg::new(ArgType::Bool).help("Keep the autosaved configuration `key` as your own."))
        .arg("name", Arg::new(ArgType::Str).help("The configuration's name (cut at 40 characters)."))
        .arg("description", Arg::new(ArgType::Str).help("A note."))
        .arg(
            "profile",
            Arg::new(ArgType::Str).help(
                "open (default): keep the open profile's bindings; none: no bindings; or a saved profile's path.",
            ),
        ),
        library_save,
    );
    add(
        "library.copy",
        CallSpec::new(
            "Copies parts of one configuration onto a device {source, target, parts?, profiles?, modes?, choices?, confirm?}. A preview unless confirm: true; refused while a profile runs; the Library's Undo (scope library) puts it back.",
        )
        .timeout(LONG_TIMEOUT)
        .arg("source", Arg::new(ArgType::Str).required().help("The source configuration's key."))
        .arg("target", Arg::new(ArgType::Str).required().help("The target device's key."))
        .arg("parts", list("setup, device_map, appearance, calibration, bindings (all if not given)."))
        .arg("profiles", list("Saved profiles whose bindings change too (paths)."))
        .arg("modes", list("Modes to copy bindings of."))
        .arg("choices", Arg::new(ArgType::Object).help("The window's choices."))
        .arg("confirm", Arg::new(ArgType::Bool).help("true: do it. Without it only the plan is answered."))
        .arg("preview", Arg::new(ArgType::Bool).help("true: only the plan, even with confirm.")),
        library_copy,
    );
    add(
        "library.swap",
        CallSpec::new(
            "Swaps parts between two devices {first, second, parts?, profiles?, confirm?}. A preview unless confirm: true; refused while a profile runs; the Library's Undo (scope library) puts it back.",
        )
        .timeout(LONG_TIMEOUT)
        .arg("first", Arg::new(ArgType::Str).required().help("A device's key."))
        .arg("second", Arg::new(ArgType::Str).required().help("The other device's key."))
        .arg("parts", list("setup, device_map, appearance, calibration, bindings (all if not given)."))
        .arg("profiles", list("Saved profiles whose bindings change too (paths)."))
        .arg("confirm", Arg::new(ArgType::Bool).help("true: do it. Without it only the plan is answered."))
        .arg("preview", Arg::new(ArgType::Bool).help("true: only the plan, even with confirm.")),
        library_swap,
    );
}

/// A refusal of the owners: the running rule is `not_ready`, anything else `refused`.
fn refusal(text: &str) -> CallError {
    let code = if text == RUNNING_TEXT {
        Code::NotReady
    } else {
        Code::Refused
    };
    CallError::new(text, code)
}

/// Like `ask`, with the owners' refusals as `refused` / `not_ready`.
fn ask_op(port: &dyn LibraryPort, method: &str, args: Vec<Value>) -> Result<Value, CallError> {
    let answer = port.call(method, args).map_err(CallError::failed)?;
    if answer.get("ok") == Some(&Value::Bool(false)) {
        let text = answer
            .get("error")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .unwrap_or("The Device Library couldn't do that.");
        return Err(refusal(text));
    }
    Ok(answer)
}

/// The device row with this key, from the Library's `devices`.
fn device_row(port: &dyn LibraryPort, key: &str) -> Result<Value, CallError> {
    if key.is_empty() {
        return Err(bad_args("Give the device's key, from library.list."));
    }
    let devices = ask(port, "devices", vec![])?;
    devices
        .as_array()
        .and_then(|list| list.iter().find(|d| d["key"].as_str() == Some(key)))
        .cloned()
        .ok_or_else(|| {
            CallError::new(
                format!("The Library has no device with the key '{key}'."),
                Code::NotFound,
            )
        })
}

/// `(name, guid)` of a device as the owners take it: its own name where the Library gives one,
/// and always its id (the window's `target(key)`).
fn target_of(row: &Value) -> (String, String) {
    let own = row["ownName"].as_str().unwrap_or_default();
    let name = if own.is_empty() {
        row["name"].as_str().unwrap_or_default()
    } else {
        own
    };
    (
        name.to_owned(),
        row["guid"].as_str().unwrap_or_default().to_owned(),
    )
}

fn text_list(args: &Map<String, Value>, name: &str) -> Result<Vec<Value>, CallError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) if items.iter().all(Value::is_string) => Ok(items.clone()),
        Some(_) => Err(bad_args(format!("{name} is a list of texts."))),
    }
}

/// A saved profile's path: an existing `.xml` file that opens like a profile (a `<profile` root
/// within its first 4 KB). A missing file is `not_found`, any other kind of file `refused` (the
/// Library would otherwise keep bindings out of a folder, a picture or a text file).
fn real_profile(path: &str) -> Result<(), CallError> {
    use std::io::Read;
    let file = std::path::Path::new(path);
    if !file.is_file() {
        return Err(CallError::new(
            format!("There's no profile file '{path}'."),
            Code::NotFound,
        ));
    }
    let xml = file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xml"));
    let mut head = Vec::new();
    let read = std::fs::File::open(file).and_then(|f| f.take(4096).read_to_end(&mut head));
    if !xml || read.is_err() || !String::from_utf8_lossy(&head).contains("<profile") {
        return Err(CallError::new(
            format!("'{path}' isn't a profile file (a saved profile is an .xml file)."),
            Code::Refused,
        ));
    }
    Ok(())
}

/// `profiles` (saved profiles' paths), each a real profile file.
fn profile_list(args: &Map<String, Value>) -> Result<Vec<Value>, CallError> {
    let list = text_list(args, "profiles")?;
    for item in &list {
        real_profile(item.as_str().unwrap_or_default())?;
    }
    Ok(list)
}

/// `parts`, every part when none is given; an unknown part is refused.
fn parts_list(args: &Map<String, Value>) -> Result<Vec<Value>, CallError> {
    let given = text_list(args, "parts")?;
    if given.is_empty() {
        return Ok(gremlin_core::library::PARTS
            .iter()
            .map(|p| json!(p))
            .collect());
    }
    for part in &given {
        let part = part.as_str().unwrap_or_default();
        if !gremlin_core::library::PARTS.contains(&part) {
            return Err(bad_args(format!(
                "'{part}' isn't a part: {}.",
                gremlin_core::library::PARTS.join(", ")
            )));
        }
    }
    Ok(given)
}

/// Previews unless `confirm: true` (and `preview` is not true).
fn confirmed(args: &Map<String, Value>) -> bool {
    flag(args, "confirm") && !flag(args, "preview")
}

fn running(p: &Parts) -> bool {
    p.state.as_ref().is_some_and(|s| s.run_active())
}

/// The path to keep the bindings of: the open profile's (`.` when it was never saved), none, or
/// a saved profile's file. `(path for the owners, what to tell)`.
fn profile_for(
    port: &dyn LibraryPort,
    guid: &str,
    asked: &str,
) -> Result<(String, String), CallError> {
    match asked {
        "none" => Ok((String::new(), "none".to_owned())),
        "" | "open" => {
            let row = ask(port, "open_profile_row", vec![json!([guid]), json!(true)])?;
            match row.get("path").and_then(Value::as_str) {
                None => Ok((String::new(), "none".to_owned())),
                Some("") => Ok((".".to_owned(), "open".to_owned())),
                Some(path) => Ok((path.to_owned(), "open".to_owned())),
            }
        }
        path => {
            real_profile(path)?;
            Ok((path.to_owned(), path.to_owned()))
        }
    }
}

pub(super) fn library_save(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    let name = str_arg(args, "name").trim();
    let description = str_arg(args, "description");
    if flag(args, "keep") {
        let key = str_arg(args, "key");
        if key.is_empty() {
            return Err(bad_args(
                "keep needs key: the autosaved configuration's key.",
            ));
        }
        let done = gremlin_core::history::made_by("api", || {
            ask_op(
                port,
                "keep",
                vec![json!(key), json!(name), json!(description)],
            )
        })?;
        let mut out = done.as_object().cloned().unwrap_or_default();
        out.insert("key".into(), json!(key));
        out.insert("kept".into(), json!(true));
        return Ok(Value::Object(out));
    }
    let row = device_row(port, str_arg(args, "device"))?;
    let (stick, guid) = target_of(&row);
    let (path, used) = profile_for(port, &guid, str_arg(args, "profile"))?;
    let done = gremlin_core::history::made_by("api", || {
        ask_op(
            port,
            "save_configuration",
            vec![
                json!(stick),
                json!(guid),
                json!(path),
                json!(name),
                json!(description),
            ],
        )
    })?;
    let setup = done["setup"].clone();
    let key = setup["key"].as_str().unwrap_or_default().to_owned();
    let active = device_row(port, str_arg(args, "device"))
        .map(|d| !key.is_empty() && d["active"].as_str() == Some(key.as_str()))
        .unwrap_or(false);
    let shown = setup["name"].as_str().unwrap_or_default();
    Ok(json!({
        "ok": true,
        "key": key,
        "device": done["device"],
        "title": setup["title"],
        "active": active,
        "profile": used,
        "name_cut": name.chars().count() > NAME_LIMIT && shown.chars().count() < name.chars().count(),
        "warnings": done["warnings"],
        "undo": "The Library has no Undo for a save: delete the configuration in the Library window.",
    }))
}

pub(super) fn library_copy(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    let source = str_arg(args, "source");
    if source.is_empty() {
        return Err(bad_args("Give source: a configuration's key."));
    }
    let (stick, guid) = target_of(&device_row(port, str_arg(args, "target"))?);
    let parts = parts_list(args)?;
    let call = vec![
        json!(source),
        json!(stick),
        json!(guid),
        Value::Array(parts),
        Value::Array(profile_list(args)?),
        Value::Array(text_list(args, "modes")?),
        args.get("choices").cloned().unwrap_or_else(|| json!({})),
    ];
    let plan = ask_op(port, "plan_copy", call.clone())?;
    if !confirmed(args) {
        return Ok(
            json!({"applied": false, "plan": plan, "note": "A preview: nothing was changed. Add confirm: true to copy."}),
        );
    }
    if running(p) {
        return Err(refusal(RUNNING_TEXT));
    }
    let done = gremlin_core::history::made_by("api", || ask_op(port, "copy", call))?;
    let mut out = done.as_object().cloned().unwrap_or_default();
    out.insert("applied".into(), json!(true));
    out.insert("plan".into(), plan);
    out.insert(
        "undo".into(),
        json!("The Library's Undo (undo with scope library) puts it back."),
    );
    Ok(Value::Object(out))
}

pub(super) fn library_swap(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = port(p)?;
    let (a_name, a_guid) = target_of(&device_row(port, str_arg(args, "first"))?);
    let (b_name, b_guid) = target_of(&device_row(port, str_arg(args, "second"))?);
    if str_arg(args, "first") == str_arg(args, "second") {
        return Err(bad_args("first and second are the same device."));
    }
    let call = vec![
        json!([a_name, a_guid]),
        json!([b_name, b_guid]),
        Value::Array(parts_list(args)?),
        Value::Array(profile_list(args)?),
    ];
    let plan = ask_op(port, "plan_swap", call.clone())?;
    if !confirmed(args) {
        return Ok(
            json!({"applied": false, "plan": plan, "note": "A preview: nothing was changed. Add confirm: true to swap."}),
        );
    }
    if running(p) {
        return Err(refusal(RUNNING_TEXT));
    }
    let done = gremlin_core::history::made_by("api", || ask_op(port, "swap", call))?;
    let mut out = done.as_object().cloned().unwrap_or_default();
    out.insert("applied".into(), json!(true));
    out.insert("plan".into(), plan);
    out.insert(
        "undo".into(),
        json!("The Library's Undo (undo with scope library) puts it back."),
    );
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests;
