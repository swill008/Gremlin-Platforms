// SPDX-License-Identifier: GPL-3.0-only

//! `library.list`, `library.get` and `library.apply`: the Device Library window's own backend
//! calls (`devices`, `contents`, `edited`, `inputs`, `plan_active`, `make_active`), so the
//! answers have the window's JSON shapes (spec page 10). All run on the main thread.

use gremlin_core::control::{CallError, Code};
use serde_json::{json, Map, Value};

use super::{bad_args, flag, not_ready, str_arg, LibraryPort, Parts};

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
