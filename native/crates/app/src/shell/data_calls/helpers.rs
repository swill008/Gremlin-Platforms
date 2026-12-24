// SPDX-License-Identifier: GPL-3.0-only

//! Small helpers shared by the data calls: errors, argument readers, the edit checks, the
//! journal step of a write and the binding, box and connection JSON.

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

/// The device a call's `device` argument names (13 S71, S124): its id in the profile's form, found
/// by the one device match (`gremlin_core::device_match`) over the program's devices and the
/// open profile's own; `None` when the call gave none. A name no device has is `not_found`, one
/// several share is `bad_args` naming their ids; an id nothing lists is taken as it is.
pub(super) fn device_arg(
    w: &World,
    args: &Map<String, Value>,
) -> Result<Option<String>, CallError> {
    use gremlin_core::device_match::{find, is_id, refusal, Candidate, Found};
    let Some(asked) = text_arg(args, "device") else {
        return Ok(None);
    };
    let mut candidates = (w.devices)();
    let _ = with_model(w, |model| {
        for d in &model.document().devices {
            let shown = (w.known_device_name)(&d.device_id);
            candidates.push(Candidate::new(&d.device_id, &[&d.device_name, &shown]));
        }
        Ok(())
    });
    match find(&candidates, asked) {
        Found::One(guid) => Ok(Some(gremlin_core::profile_model::normalize_uuid(&guid))),
        Found::Missing if is_id(asked) => {
            Ok(Some(gremlin_core::profile_model::normalize_uuid(asked)))
        }
        other => {
            let (text, code) = refusal(&other, asked.trim()).unwrap_or_default();
            Err(CallError::new(text, Code::from_text(code)))
        }
    }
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

/// The refusals of every write inside the lend, before the model is asked (13 S58 (4), S187):
/// the profile is running, or a settings dialog of the Binding Flow Editor has edits not
/// applied (15 PLG-PANE-CHECK: the Applier's sentence).
pub(super) fn edit_check(model: &ProfileModel) -> Result<(), CallError> {
    if model.edits_locked() {
        return Err(not_ready(RUNNING));
    }
    if model.settings_have_edits() {
        return Err(not_ready(PANE_OPEN));
    }
    Ok(())
}

/// A refusal the model gave once asked (a loop with no Wait box, a type the box doesn't take,
/// a change that can't be put back): `refused` with its sentence (13 S187).
pub(super) fn refusal_error(r: Refusal) -> CallError {
    CallError::new(r.0, Code::Refused)
}

/// One journal step of a write: `f`'s change, captured by the model (`capture_change`), so
/// Undo and Redo put back exactly the inputs and boxes it touched (13 S188). On an error the
/// change is played back and there is no step. The inputs it changed, and those whose starts
/// reach a box it changed, are remembered by the model, so their History entries are marked
/// "(by API)" whoever saves (13 S7).
pub(super) fn recorded<T>(
    model: &mut ProfileModel,
    text: String,
    f: impl FnOnce(&mut ProfileModel) -> Result<T, CallError>,
) -> Result<(T, Step), CallError> {
    let (result, change) = model.capture_change(f);
    match result {
        Err(error) => {
            if let Err(refusal) = model.play_change(&change, true) {
                ::log::warn!(target: "system", "API: a refused change was not put back: {refusal}");
            }
            Err(error)
        }
        Ok(value) => {
            model.mark_api_changed(change.inputs());
            Ok((
                value,
                Step {
                    profile: model.id(),
                    text,
                    change: Some(change),
                    settings: None,
                    replay: None,
                },
            ))
        }
    }
}

/// The journal keeps steps of the open profile only (another one opened since drops them).
pub(super) fn follow_profile(w: &World) {
    let mut current = None;
    w.open.with(&mut |model| current = model.map(|m| m.id()));
    w.journal.forget_other_profiles(current);
}

/// The step changed something: its model change, its settings or its own play-back. A write
/// that changed nothing (the same Note, a binding moved to its own place) keeps no step, as the
/// person's own list makes none (16 S91): its Undo would play nothing and it would clear Redo.
pub(super) fn keeps(step: &Step) -> bool {
    step.settings.is_some()
        || step.replay.is_some()
        || step.change.as_ref().is_some_and(|c| !c.is_empty())
}

/// A step made: kept for Undo (when it [`keeps`] anything), the pages told, logged.
pub(super) fn finish_step(w: &World, step: Step) -> String {
    let text = step.text.clone();
    if !keeps(&step) {
        ::log::info!(target: "system", "API: {text} (nothing changed)");
        return text;
    }
    // S2: the model tells the journal of every mode renamed or deleted from now on.
    let journal: Weak<dyn gremlin_core::profile_model::OutsideSteps> =
        Arc::downgrade(&w.journal) as _;
    w.open.with(&mut |model| {
        if let Some(model) = model {
            model.watch_outside_steps(journal.clone());
        }
    });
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
    let device = device_arg(w, args)?.unwrap_or_default();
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
    Ok((InputKey::new(&device, kind, id, &mode), direction))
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

/// Where a binding is: its input and its place among the input's starts, by its start's id.
pub(super) fn start_of(model: &ProfileModel, id: &str) -> Option<(InputKey, usize)> {
    model.inputs().find_map(|input| {
        input
            .bindings
            .iter()
            .position(|b| b.id == id)
            .map(|index| (InputKey::of(input), index))
    })
}

pub(super) fn unknown_binding(id: &str) -> CallError {
    not_found(format!("No binding or box '{id}' in the open profile."))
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

/// A box's shown name: core's one rule (its own label, a Merge Axis' "Merge Axis 2", else its
/// kind's name; `profile_model::box_name`, public at the merge).
pub(super) fn box_name(action: &Element) -> String {
    gremlin_core::profile_model::box_name(action)
}

/// One box as `bindings.get` gives it (13 S71): {id, kind, name, properties, place?}, with
/// `unfinished` and a Map to Keyboard's `keys`. `place` is its saved place (R4).
pub(super) fn box_json(model: &ProfileModel, action: &Element) -> Value {
    let kind = action.attribute("type").unwrap_or_default();
    let mut out = json!({
        "id": action.attribute("id").unwrap_or_default(),
        "kind": kind,
        "name": box_name(action),
        "properties": Value::Object(properties_of(action)),
        "unfinished": unfinished(model, action),
    });
    if kind == "map-to-keyboard" {
        out["keys"] = Value::Array(keys_of(action));
    }
    if let Some(place) = flow::place_of(action) {
        out["place"] = json!({"x": place.x, "y": place.y});
    }
    out
}

/// One connection as `bindings.get` gives it: {id, from {box, point}, to {box}, order}; a
/// start's `box` is the binding's id.
pub(super) fn connection_json(c: &BoxConnection) -> Value {
    json!({
        "id": c.id,
        "from": {"box": c.from, "point": c.point},
        "to": {"box": c.to},
        "order": c.order,
    })
}

/// Gives each row's `input.name` (13 S71: the control's own title, `World::input_name`), with
/// the profile let go: the stick's names are the program's, never asked inside the lend (R7).
pub(super) fn name_inputs<'a>(w: &World, rows: impl IntoIterator<Item = &'a mut Value>) {
    let mut rows: Vec<&mut Value> = rows.into_iter().collect();
    name_devices(w, rows.iter_mut().map(|r| &mut **r));
    for row in rows {
        let device = row["device"].as_str().unwrap_or_default().to_owned();
        let input = &mut row["input"];
        let (Ok(kind), Some(id)) = (
            InputType::from_name(input["type"].as_str().unwrap_or_default()),
            input["id"].as_i64(),
        ) else {
            continue;
        };
        input["name"] = json!((w.input_name)(&device, kind, id));
    }
}

/// Names a row's device from the known device facts when the open profile has no name for it
/// yet (13 S71): a binding added before the first save has no entry in the device list.
fn name_devices<'a>(w: &World, rows: impl IntoIterator<Item = &'a mut Value>) {
    for row in rows {
        if row["device_name"].as_str().is_some_and(|n| !n.is_empty()) {
            continue;
        }
        let device = row["device"].as_str().unwrap_or_default().to_owned();
        row["device_name"] = json!((w.known_device_name)(&device));
    }
}

/// One binding as `bindings.list` gives it (13 S71): {id (its start), device, device_name,
/// mode, input {type, id, direction?, name, custom_name}, actions (the names of the boxes it
/// reaches, in connection order), behavior, note}. A row a mode inherits gets
/// `inherited_from` from its caller; `input.name` is given by [`name_inputs`] once the profile
/// is let go.
pub(super) fn binding_row(
    model: &ProfileModel,
    graph: &FlowGraph,
    input: &Input,
    index: usize,
) -> Value {
    let key = InputKey::of(input);
    let binding = &input.bindings[index];
    let actions: Vec<Value> = reached_boxes_in(graph, model.document(), &binding.id)
        .into_iter()
        .map(|a| json!(box_name(a)))
        .collect();
    let direction = binding
        .virtual_button
        .as_ref()
        .and_then(|vb| vb.child("hat-direction"))
        .and_then(Element::text);
    let mut input_json = json!({
        "type": key.input_type.name(),
        "id": key.input_id,
        "name": "",
        "custom_name": input.action_name,
    });
    if let Some(direction) = direction {
        input_json["direction"] = json!(direction);
    }
    json!({
        "id": binding.id,
        "device": input.device_id,
        "device_name": device_name(model, &input.device_id),
        "mode": input.mode,
        "input": input_json,
        "behavior": binding.behavior,
        "note": binding_note(Some(binding)),
        "actions": actions,
    })
}
