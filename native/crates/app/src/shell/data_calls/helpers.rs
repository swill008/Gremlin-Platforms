// SPDX-License-Identifier: GPL-3.0-only

//! Small helpers shared by the data calls: errors, argument readers, the edit checks and
//! //! the binding and action JSON.

use super::*;

// ---- small helpers ---------------------------------------------------------------------

pub(super) fn not_ready(text: &str) -> CallError {
    CallError::new(text, Code::NotReady)
}

pub(super) fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

pub(super) fn not_found(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::NotFound)
}

pub(super) fn text_arg<'a>(args: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

pub(super) fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// `f` over the open profile; `not_ready` when none is open.
pub(super) fn with_model<T>(
    w: &World,
    f: impl FnOnce(&mut ProfileModel) -> Result<T, CallError>,
) -> Result<T, CallError> {
    let mut f = Some(f);
    let mut out: Result<T, CallError> = Err(not_ready(NO_PROFILE));
    w.open.with(&mut |model| {
        if let (Some(model), Some(f)) = (model, f.take()) {
            out = f(model);
        }
    });
    out
}

/// The window's answer to a call with no arguments (None without a window or an answer).
pub(super) fn window_value(w: &World, name: &str) -> Option<Value> {
    w.window.as_ref()?.call(name, &json!([])).ok()
}

/// The mode the toolbar shows ("" when the window can't say).
pub(super) fn shown_mode(w: &World) -> Option<String> {
    window_value(w, "current_mode")
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|m| !m.is_empty())
}

/// The refusals of every write, before the profile is lent: an action pane with edits not
/// applied (a window read, never inside a lend).
pub(super) fn pane_check(w: &World) -> Result<(), CallError> {
    if (w.pane_dirty)() {
        return Err(not_ready(PANE_OPEN));
    }
    Ok(())
}

/// The refusals of every write inside the lend: running, an open pane on one of the inputs.
pub(super) fn edit_check(model: &ProfileModel, keys: &[InputKey]) -> Result<(), CallError> {
    if model.edits_locked() {
        return Err(not_ready(RUNNING));
    }
    if model
        .drafts()
        .iter()
        .any(|d| d.real().is_some_and(|real| keys.contains(real)))
    {
        return Err(not_ready(PANE_ON_INPUT));
    }
    Ok(())
}

/// The inputs as they are now (for a step's before or after).
pub(super) fn snapshots(model: &ProfileModel, keys: &[InputKey]) -> Vec<Option<InputSnapshot>> {
    keys.iter()
        .map(|k| model.input_snapshot_keeping_empty(k))
        .collect()
}

/// Puts the inputs back as they were (a write that failed half way).
pub(super) fn put_back(
    model: &mut ProfileModel,
    keys: &[InputKey],
    before: &[Option<InputSnapshot>],
) {
    for (key, snapshot) in keys.iter().zip(before).rev() {
        let _ = model.put_input(key, snapshot.as_ref(), false);
    }
}

/// One journal step of a write. The inputs it changed are remembered by the model, so
/// their History entries are marked "(by API)" whoever saves (13 S7).
pub(super) fn step_of(
    model: &mut ProfileModel,
    text: String,
    keys: Vec<InputKey>,
    before: Vec<Option<InputSnapshot>>,
) -> Step {
    let after = snapshots(model, &keys);
    let changed: Vec<InputKey> = keys
        .iter()
        .zip(before.iter().zip(&after))
        .filter(|(_, (b, a))| b != a)
        .map(|(k, _)| k.clone())
        .collect();
    model.mark_api_changed(&changed);
    Step {
        profile: model.id(),
        text,
        inputs: keys
            .into_iter()
            .zip(before)
            .zip(after)
            .map(|((key, before), after)| Touched { key, before, after })
            .collect(),
        settings: None,
        replay: None,
    }
}

/// The journal keeps steps of the open profile only (another one opened since drops them).
pub(super) fn follow_profile(w: &World) {
    let mut current = None;
    w.open.with(&mut |model| current = model.map(|m| m.id()));
    w.journal.forget_other_profiles(current);
}

/// A step made: kept for Undo, the pages told, logged.
pub(super) fn finish_step(w: &World, step: Step) -> String {
    let text = step.text.clone();
    w.journal.push(step);
    w.open.announce();
    ::log::info!(target: "system", "API: {text}");
    text
}

pub(super) fn input_type_of(name: &str) -> Result<InputType, CallError> {
    match name {
        "button" => Ok(InputType::JoystickButton),
        "axis" => Ok(InputType::JoystickAxis),
        "hat" => Ok(InputType::JoystickHat),
        "key" => Ok(InputType::Keyboard),
        other => Err(bad(format!(
            "The input type '{other}' is not one of button, axis, hat, key."
        ))),
    }
}

/// The input of `args` (device, input, mode): its key and the hat direction asked for.
pub(super) fn key_of(
    w: &World,
    args: &Map<String, Value>,
) -> Result<(InputKey, Option<String>), CallError> {
    let device = text_arg(args, "device").unwrap_or_default();
    let input = args.get("input").cloned().unwrap_or(Value::Null);
    let kind = input_type_of(input["type"].as_str().unwrap_or_default())?;
    let id = input["id"]
        .as_i64()
        .ok_or_else(|| bad("The input needs a whole-number id."))?;
    let direction = input["direction"].as_str().map(str::to_owned);
    if direction.is_some() && kind != InputType::JoystickHat {
        return Err(bad("Only a hat has directions."));
    }
    if let Some(d) = &direction {
        gremlin_core::event::HatDirection::from_name(d)
            .map_err(|_| bad(format!("'{d}' is not a hat direction.")))?;
    }
    let mode = text_arg(args, "mode")
        .map(str::to_owned)
        .or_else(|| shown_mode(w))
        .unwrap_or_default();
    Ok((InputKey::new(device, kind, id, &mode), direction))
}

/// The mode of a key: given, else the profile's first.
pub(super) fn with_mode(model: &ProfileModel, mut key: InputKey) -> Result<InputKey, CallError> {
    if key.mode.is_empty() {
        key.mode = model.first_mode();
    }
    if !model.mode_exists(&key.mode) {
        return Err(not_found(format!(
            "The profile has no mode '{}'.",
            key.mode
        )));
    }
    Ok(key)
}

/// Where a binding is: its input and place, by its root action's id.
pub(super) fn find_binding(model: &ProfileModel, root: &str) -> Option<(InputKey, usize)> {
    model.inputs().find_map(|input| {
        input
            .bindings
            .iter()
            .position(|b| b.root_action == root)
            .map(|index| (InputKey::of(input), index))
    })
}

/// The binding holding an action anywhere in its tree.
pub(super) fn find_binding_holding(model: &ProfileModel, id: &str) -> Option<(InputKey, usize)> {
    if let Some(found) = find_binding(model, id) {
        return Some(found);
    }
    model.inputs().find_map(|input| {
        input
            .bindings
            .iter()
            .position(|b| {
                model.action(&b.root_action).is_some_and(|root| {
                    walk_actions(model.document(), root)
                        .iter()
                        .any(|a| a.attribute("id") == Some(id))
                })
            })
            .map(|index| (InputKey::of(input), index))
    })
}

pub(super) fn unknown_binding(id: &str) -> CallError {
    not_found(format!("No binding or action '{id}' in the open profile."))
}

/// The device's name as the open profile stored it.
pub(super) fn device_name(model: &ProfileModel, device: &str) -> String {
    model
        .document()
        .devices
        .iter()
        .find(|d| d.device_id.eq_ignore_ascii_case(device))
        .map(|d| d.device_name.clone())
        .unwrap_or_default()
}

/// An action's settings: {name: value text}.
pub(super) fn properties_of(action: &Element) -> Map<String, Value> {
    let mut out = Map::new();
    for p in action.elements().filter(|e| e.tag == "property") {
        let Some(name) = p.child("name").and_then(Element::text) else {
            continue;
        };
        let value = p.child("value").and_then(Element::text).unwrap_or_default();
        out.insert(name, json!(value));
    }
    out
}

/// Map to Keyboard's keys: [{scan, extended}].
pub(super) fn keys_of(action: &Element) -> Vec<Value> {
    action
        .elements()
        .filter(|e| e.tag == "input")
        .map(|input| {
            let scan = property_text(input, "scan-code")
                .and_then(|t| t.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let extended = property_text(input, "is-extended")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("true"));
            json!({"scan": scan, "extended": extended})
        })
        .collect()
}

pub(super) fn unfinished(model: &ProfileModel, action: &Element) -> bool {
    model.rules().is_some_and(|r| !r.is_valid(action))
}

/// One action of a binding as the API shows it.
pub(super) fn action_json(model: &ProfileModel, action: &Element, details: bool) -> Value {
    let tag = action.attribute("type").unwrap_or_default();
    let mut out = json!({
        "id": action.attribute("id").unwrap_or_default(),
        "type": tag,
        "name": action_name(tag),
        "unfinished": unfinished(model, action),
    });
    if details {
        out["settings"] = Value::Object(properties_of(action));
        if tag == "map-to-keyboard" {
            out["keys"] = Value::Array(keys_of(action));
        }
        let id = action.attribute("id").unwrap_or_default();
        if let Some(children) = model.container(id, "actions") {
            out["actions"] = json!(children);
        }
    }
    out
}

/// One binding as `bindings.list` gives it.
pub(super) fn binding_row(model: &ProfileModel, input: &Input, index: usize) -> Value {
    let key = InputKey::of(input);
    let binding = &input.bindings[index];
    let root = model.action(&binding.root_action);
    let actions: Vec<Value> = model
        .container(&binding.root_action, "actions")
        .unwrap_or_default()
        .iter()
        .filter_map(|id| model.action(id))
        .map(|a| action_json(model, a, false))
        .collect();
    let direction = binding
        .virtual_button
        .as_ref()
        .and_then(|vb| vb.child("hat-direction"))
        .and_then(Element::text);
    let mut input_json = json!({"type": key.input_type.name(), "id": key.input_id});
    if let Some(direction) = direction {
        input_json["direction"] = json!(direction);
    }
    json!({
        "id": binding.root_action,
        "device": input.device_id,
        "device_name": device_name(model, &input.device_id),
        "mode": input.mode,
        "input": input_json,
        "index": index,
        "behavior": binding.behavior,
        "note": binding_note(root),
        "actions": actions,
    })
}
