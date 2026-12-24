// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.add`, `bindings.set`, `bindings.remove` and `bindings.move` (13 S72), and the
//! setting writers `bindings.connect` shares.

use super::*;

// ---- bindings: write ---------------------------------------------------------------------

/// The text of a setting's value for its property type; None when it doesn't fit.
pub(super) fn value_text(kind: &str, value: &Value) -> Option<String> {
    match kind {
        "int" => value
            .as_i64()
            .or_else(|| value.as_str().and_then(|t| t.trim().parse().ok()))
            .map(|n| n.to_string()),
        "float" => value
            .as_f64()
            .or_else(|| value.as_str().and_then(|t| t.trim().parse().ok()))
            .map(|n| {
                let text = n.to_string();
                if text.contains('.') || text.contains('e') {
                    text
                } else {
                    format!("{text}.0")
                }
            }),
        "bool" => value
            .as_bool()
            .map(|b| gremlin_core::profile_xml::py_bool(b).to_owned()),
        _ => match value {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(gremlin_core::profile_xml::py_bool(*b).to_owned()),
            _ => None,
        },
    }
}

/// Map to Keyboard's `keys` setting: [(scan code, extended)].
pub(super) fn keys_setting(value: &Value) -> Result<Vec<(u16, bool)>, CallError> {
    let list = value
        .as_array()
        .ok_or_else(|| bad("keys is a list of {scan, extended}."))?;
    list.iter()
        .map(|k| {
            let scan = k["scan"]
                .as_u64()
                .and_then(|s| u16::try_from(s).ok())
                .ok_or_else(|| bad("Each key needs its scan code: {scan, extended}."))?;
            Ok((scan, k["extended"].as_bool().unwrap_or(false)))
        })
        .collect()
}

/// Writes named settings onto a box's settings by each property's own type. The names
/// changed, or why not (an unknown name lists the known ones: a `settings` that carries other
/// actions is one, 13 S72).
pub(super) fn write_settings(
    action: &mut Element,
    settings: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let known: Vec<String> = properties_of(action).keys().cloned().collect();
    let title = shown_name(action.attribute("type").unwrap_or_default());
    let mut changed = Vec::new();
    for (name, value) in settings {
        if name == "keys" && action.attribute("type") == Some("map-to-keyboard") {
            let keys = keys_setting(value).map_err(|e| e.text)?;
            action
                .children
                .retain(|n| !matches!(n, Node::Element(e) if e.tag == "input"));
            write_keys(action, &keys);
            changed.push(name.clone());
            continue;
        }
        let Some(kind) = gremlin_core::action_write::first_property(action, name)
            .map(|p| p.attribute("type").unwrap_or("string").to_owned())
        else {
            return Err(format!(
                "{title} has no setting '{name}'; it has: {}.",
                known.join(", ")
            ));
        };
        let text = value_text(&kind, value)
            .ok_or_else(|| format!("The setting '{name}' takes a {kind} value."))?;
        set_property(action, name, &kind, &text);
        changed.push(name.clone());
    }
    Ok(changed)
}

/// A Map to vJoy's output: (vjoy, kind, id).
pub(super) fn vjoy_output_of(action: &Element) -> Option<(u32, Kind, u32)> {
    if action.attribute("type") != Some("map-to-vjoy") {
        return None;
    }
    let number =
        |name: &str| property_text(action, name).and_then(|t| t.trim().parse::<u32>().ok());
    let kind = match property_text(action, "vjoy-input-type")?.trim() {
        "axis" => Kind::Axis,
        "hat" => Kind::Hat,
        _ => Kind::Button,
    };
    Some((number("vjoy-device-id")?, kind, number("vjoy-input-id")?))
}

/// "Button" in "vJoy 1 Button 5" (the plugin window's words).
pub(super) fn output_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Button => "Button",
        Kind::Axis => "Axis",
        Kind::Hat => "Hat",
        Kind::Key => "Key",
    }
}

pub(super) fn vjoy_not_set_up(vjoy: u32) -> CallError {
    not_ready(&format!(
        "vJoy {vjoy} is not set up as an output. Set it up first, then try again."
    ))
}

/// The binding's behaviour and virtual button for an input and the `behavior` asked for.
pub(super) fn behavior_for(
    key: &InputKey,
    direction: Option<&str>,
    behavior: Option<&str>,
) -> Result<(InputType, Option<Element>), CallError> {
    if let Some(direction) = direction {
        let mut vb = Element::new("virtual-button");
        vb.children.push(Node::Element(Element::with_text(
            "hat-direction",
            direction,
        )));
        return Ok((InputType::JoystickButton, Some(vb)));
    }
    match behavior {
        None => Ok((key.input_type, None)),
        Some("button") if key.input_type == InputType::JoystickAxis => Ok((
            InputType::JoystickButton,
            default_virtual_button(InputType::JoystickAxis),
        )),
        Some(b) if b == key.input_type.name() => Ok((key.input_type, None)),
        Some(b) => Err(bad(format!(
            "A {} can't work as '{b}' (an axis can work as a button; a hat direction is given in input.direction).",
            key.input_type.name()
        ))),
    }
}

/// The settings of an `action {type, settings}` argument, its kind checked against the
/// registry (`actions.types`).
pub(super) fn new_box_args(
    action: &Value,
) -> Result<
    (
        String,
        &'static action_registry::ActionDeclaration,
        Map<String, Value>,
    ),
    CallError,
> {
    let tag = action["type"].as_str().unwrap_or_default().to_owned();
    let Some(kind) = action_registry::get(&tag) else {
        let known: Vec<&str> = action_registry::all().iter().map(|d| d.tag).collect();
        return Err(bad(format!(
            "No action type '{tag}'; the types are: {}.",
            known.join(", ")
        )));
    };
    let settings = match &action["settings"] {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err(bad("action.settings is an object {name: value}.")),
    };
    Ok((tag, kind, settings))
}

/// The settings written onto a new box, then its checks: complete with them, and a vJoy output
/// its module claims or can claim. The output to select once the profile is let go.
pub(super) fn fill_new_box(
    model: &mut ProfileModel,
    claims: &dyn ClaimPort,
    id: &str,
    settings: &Map<String, Value>,
) -> Result<Option<(u32, Kind, u32)>, CallError> {
    fill_box(model, id, |a| write_settings(a, settings))
        .map_err(refusal_error)?
        .map_err(bad)?;
    let Some(action) = model.action(id).cloned() else {
        return Err(CallError::failed("The box wasn't made."));
    };
    let tag = action.attribute("type").unwrap_or_default();
    if unfinished(model, &action) {
        let why = model
            .rules()
            .map(|r| r.errors(&action).join(" "))
            .unwrap_or_default();
        return Err(bad(format!(
            "{} isn't complete with these settings: {why}",
            shown_name(tag)
        )));
    }
    match vjoy_output_of(&action) {
        Some((vjoy, kind, id)) => match claims.claimed(vjoy, kind, id) {
            None => Err(vjoy_not_set_up(vjoy)),
            Some(false) => Ok(Some((vjoy, kind, id))),
            Some(true) => Ok(None),
        },
        None => Ok(None),
    }
}

/// Selects the output the API's new box sends to in its module file, with the profile let go
/// (as the Applier does), and remembers it for the API's Undo (Q10). The outputs selected.
pub(super) fn select_tick(w: &World, profile: u64, tick: Option<(u32, Kind, u32)>) -> Vec<String> {
    let mut ticked = Vec::new();
    if let Some((vjoy, kind, id)) = tick {
        if w.claims.claim(vjoy, kind, id) {
            ticked.push(format!("vJoy {vjoy} {} {id}", output_word(kind)));
            let tick = ApiTick {
                profile,
                vjoy,
                kind,
                id,
            };
            let mut held = lock(&w.api_ticks);
            if !held.contains(&tick) {
                held.push(tick);
            }
        } else {
            ::log::warn!(target: "system", "API: vJoy {vjoy} {} {id} could not be selected in its output module", kind.name());
        }
    }
    ticked
}

/// `bindings.add`: a start with one box connected from it, both made by the one builder the
/// Applier uses (15 S9), in one journal step. Answers {id (the binding's), box, changed,
/// undo: true}.
pub(super) fn bindings_add(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (key, direction) = key_of(w, args)?;
    let action = args.get("action").cloned().unwrap_or(Value::Null);
    let (tag, kind, settings) = new_box_args(&action)?;
    let (behavior, virtual_button) =
        behavior_for(&key, direction.as_deref(), text_arg(args, "behavior"))?;
    if !kind.inputs.contains(&behavior) {
        return Err(bad(format!(
            "{} doesn't work on a {}.",
            shown_name(&tag),
            behavior.name()
        )));
    }
    if tag == "map-to-vjoy" && !(w.vjoy_output)() {
        return Err(not_ready("No vJoy device is set up as an output."));
    }
    // What the new box's template reads, asked before the profile is lent (R7, L5).
    let env = w.boxes.env(&tag, behavior);
    let note = text_arg(args, "note").unwrap_or_default().to_owned();
    let replace = flag(args, "replace");
    follow_profile(w);
    let claims = Arc::clone(&w.claims);
    let (answer, step, tick) = with_model(w, |model| {
        edit_check(model)?;
        let key = with_mode(model, key)?;
        let text = format!(
            "Add {} to {} {} in {}",
            shown_name(&tag),
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        let ((built, tick), step) = recorded(model, text, |model| {
            let built = build(
                model,
                NewBinding {
                    key: key.clone(),
                    behavior,
                    virtual_button,
                    replace,
                    actions: vec![NewAction {
                        tag: tag.clone(),
                        env,
                        fill: Box::new(|_: &mut Element| {}),
                    }],
                    note,
                    plugin_command: None,
                },
                w.boxes.as_ref(),
            )
            .map_err(refusal_error)?;
            let made = built.boxes.first().cloned().unwrap_or_default();
            let tick = fill_new_box(model, claims.as_ref(), &made, &settings)?;
            Ok((built, tick))
        })?;
        let made = built.boxes.first().cloned().unwrap_or_default();
        Ok((
            json!({
                "id": built.start,
                "box": made,
                "changed": ["binding", "box"],
                "mode": key.mode,
                "undo": true,
            }),
            step,
            tick,
        ))
    })?;
    let mut answer = answer;
    answer["selected"] = json!(select_tick(w, step.profile, tick));
    answer["undo"] = json!(keeps(&step));
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// The behaviour a binding of `key`'s input may be treated as (`treat_as`): the input's own
/// type, or a button for an axis or a hat (04 S69); a key's binding has no Treat as.
pub(super) fn treat_as_for(key: &InputKey, name: &str) -> Result<InputType, CallError> {
    let wanted = input_type_of(name)?;
    let own = key.input_type;
    let fits = match own {
        InputType::JoystickAxis | InputType::JoystickHat => {
            wanted == own || wanted == InputType::JoystickButton
        }
        InputType::JoystickButton => wanted == own,
        _ => false,
    };
    if !fits {
        return Err(bad(format!(
            "A binding of a {} can't be treated as '{name}' (an axis or a hat can be treated as a button).",
            own.name()
        )));
    }
    Ok(wanted)
}

/// `bindings.set`: a box's settings (`set_box_settings`), or a binding's Note (`set_note`) or
/// Treat as (`set_behavior`, which removes the start's connections: `confirm`; 05 S46).
pub(super) fn bindings_set(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let settings = args
        .get("settings")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let note = text_arg(args, "note").map(str::to_owned);
    let treat_as = text_arg(args, "treat_as").map(str::to_owned);
    let confirm = flag(args, "confirm");
    if settings.is_empty() && note.is_none() && treat_as.is_none() {
        return Err(bad("Give settings, a note or treat_as."));
    }
    follow_profile(w);
    let (answer, step) = with_model(w, |model| {
        edit_check(model)?;
        let start = start_of(model, &id);
        let action = model.action(&id).cloned();
        if start.is_none() && action.is_none() {
            return Err(unknown_binding(&id));
        }
        if (note.is_some() || treat_as.is_some()) && start.is_none() {
            return Err(bad(
                "A Note and Treat as belong to a binding: give the binding's id.",
            ));
        }
        if start.is_some() && !settings.is_empty() {
            return Err(bad(
                "A binding has no settings; give one of its boxes' ids.",
            ));
        }
        // Treat as (04 S69-S70): checked, and confirmed when it removes connections, before
        // anything changes.
        let behavior = match (&treat_as, &start) {
            (Some(name), Some((key, index))) => {
                let wanted = treat_as_for(key, name)?;
                let binding = model.input(key).and_then(|i| i.bindings.get(*index));
                let now = binding.and_then(|b| InputType::from_name(&b.behavior).ok());
                let connections = binding.map_or(0, |b| b.connections.len());
                if now == Some(wanted) {
                    None
                } else {
                    if connections > 0 && !confirm {
                        return Err(CallError::new(
                            format!(
                                "Treating the binding as '{name}' removes its {connections} connection(s); it needs confirm: true."
                            ),
                            Code::Refused,
                        ));
                    }
                    Some(wanted)
                }
            }
            _ => None,
        };
        let used_by = match &action {
            Some(_) => model.users_of(&id).len(),
            None => 1,
        };
        let was_valid = action.as_ref().is_some_and(|a| !unfinished(model, a));
        let (changed, mut step) = recorded(model, String::new(), |model| {
            let mut changed: Vec<String> = Vec::new();
            if let Some(wanted) = behavior {
                model.set_behavior(&id, wanted).map_err(refusal_error)?;
                changed.push("treat_as".to_owned());
            }
            if let Some(note) = &note {
                model.set_note(&id, note).map_err(refusal_error)?;
                changed.push("note".to_owned());
            }
            if !settings.is_empty() {
                let names = fill_box(model, &id, |a| write_settings(a, &settings))
                    .map_err(refusal_error)?
                    .map_err(bad)?;
                changed.extend(names);
                if let Some(now) = model.action(&id).cloned() {
                    if was_valid && unfinished(model, &now) {
                        let why = model
                            .rules()
                            .map(|r| r.errors(&now).join(" "))
                            .unwrap_or_default();
                        return Err(bad(format!("That would leave the box incomplete: {why}")));
                    }
                }
            }
            Ok(changed)
        })?;
        let what = match &action {
            Some(a) => shown_name(a.attribute("type").unwrap_or_default()),
            None => "a binding".to_owned(),
        };
        step.text = format!("Change {what} ({})", changed.join(", "));
        Ok((
            json!({"id": id, "changed": changed, "used_by": used_by, "undo": true}),
            step,
        ))
    })?;
    let mut answer = answer;
    answer["undo"] = json!(keeps(&step));
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// `bindings.remove`: a binding with the boxes only it reaches (`remove_start`; 05 S126), or one
/// box with its connections, the boxes after it staying (`delete_boxes`; 16 S82).
pub(super) fn bindings_remove(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    follow_profile(w);
    let (removed, step) = with_model(w, |model| {
        edit_check(model)?;
        let start = start_of(model, &id);
        if start.is_none() && model.action(&id).is_none() {
            return Err(not_found(format!(
                "No binding or box '{id}' in the open profile."
            )));
        }
        let text = match &start {
            Some((key, _)) => format!(
                "Remove a binding of {} {} in {}",
                key.input_type.name(),
                key.input_id,
                key.mode
            ),
            None => format!(
                "Remove {}",
                model.action(&id).map(box_name).unwrap_or_default()
            ),
        };
        recorded(model, text, |model| {
            if start.is_some() {
                model.remove_start(&id).map_err(refusal_error)?;
                Ok("binding")
            } else {
                model
                    .delete_boxes(&[id.as_str()], &[])
                    .map_err(refusal_error)?;
                Ok("box")
            }
        })
    })?;
    let undo = keeps(&step);
    let text = finish_step(w, step);
    Ok(json!({"id": id, "removed": 1, "changed": [removed], "undo": undo, "text": text}))
}

/// `bindings.move {id, to}`: a binding's place among its input's starts (`move_start`), and
/// nothing else (13 S72).
pub(super) fn bindings_move(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let to = args.get("to").and_then(Value::as_u64).unwrap_or(0) as usize;
    follow_profile(w);
    let step = with_model(w, |model| {
        edit_check(model)?;
        let (key, _) = start_of(model, &id).ok_or_else(|| {
            not_found(format!(
                "No binding '{id}' in the open profile (give the binding's id)."
            ))
        })?;
        let count = model.starts_of(&key).len();
        if to >= count {
            return Err(bad(format!(
                "The input has {count} bindings: 'to' is 0 to {}.",
                count - 1
            )));
        }
        // `to` counts from 0 (the argument's help says so); the words count places from 1
        // (13 S72: "place 1" is the first), the same number the model takes.
        let place = u32::try_from(to + 1).unwrap_or(u32::MAX);
        let text = format!(
            "Move a binding of {} {} in {} to place {place}",
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        recorded(model, text, |model| {
            model.move_start(&id, place).map_err(refusal_error)
        })
        .map(|((), step)| step)
    })?;
    let undo = keeps(&step);
    let text = finish_step(w, step);
    let changed: &[&str] = if undo { &["order"] } else { &[] };
    Ok(json!({"id": id, "index": to, "changed": changed, "undo": undo, "text": text}))
}
