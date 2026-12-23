// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.add`, `bindings.set`, `bindings.remove` and `bindings.move`.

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

/// Writes named settings onto an action by each property's own type. The names changed,
/// or why not (an unknown name lists the known ones).
pub(super) fn write_settings(
    action: &mut Element,
    settings: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let known: Vec<String> = properties_of(action).keys().cloned().collect();
    let title = action_title(action.attribute("type").unwrap_or_default());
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

/// `bindings.add`.
pub(super) fn bindings_add(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (key, direction) = key_of(w, args)?;
    let action = args.get("action").cloned().unwrap_or(Value::Null);
    let tag = action["type"].as_str().unwrap_or_default().to_owned();
    let Some((_, _, kinds)) = gremlin_actions::plugin_table::PLUGINS
        .iter()
        .find(|(t, _, _)| *t == tag)
    else {
        return Err(bad(format!(
            "No action type '{tag}' (actions.types lists them)."
        )));
    };
    let settings = match &action["settings"] {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err(bad("action.settings is an object {name: value}.")),
    };
    let (behavior, virtual_button) =
        behavior_for(&key, direction.as_deref(), text_arg(args, "behavior"))?;
    if !kinds.contains(&behavior) {
        return Err(bad(format!(
            "{} doesn't work on a {}.",
            action_title(&tag),
            behavior.name()
        )));
    }
    if tag == "map-to-vjoy" && !(w.vjoy_output)() {
        return Err(not_ready("No vJoy device is set up as an output."));
    }
    let env = (w.env_for)(&tag, behavior);
    let note = text_arg(args, "note").unwrap_or_default().to_owned();
    let replace = flag(args, "replace");
    pane_check(w)?;
    follow_profile(w);
    let claims = Arc::clone(&w.claims);
    let (answer, step, tick) = with_model(w, |model| {
        let key = with_mode(model, key)?;
        edit_check(model, std::slice::from_ref(&key))?;
        let keys = vec![key.clone()];
        let before = snapshots(model, &keys);
        // A scratch action of the type: nested types are refused before anything changes.
        let made = build(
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
                root_properties: Vec::new(),
            },
        );
        let fail = |model: &mut ProfileModel, error: CallError| {
            put_back(model, &keys, &before);
            Err(error)
        };
        let built = match made {
            Ok(built) => built,
            Err(text) if text == RUNNING => return fail(model, not_ready(RUNNING)),
            Err(text) => return fail(model, CallError::failed(text)),
        };
        let action_id = built.actions[0].clone();
        if model.action(&action_id).is_some_and(holds_actions) {
            return fail(
                model,
                bad(format!(
                    "{} holds other actions; bindings.add makes flat actions only for now.",
                    action_title(&tag)
                )),
            );
        }
        let written = model.edit_action_unnoted(&action_id, |a| write_settings(a, &settings));
        match written {
            Some(Ok(_)) => {}
            Some(Err(text)) => return fail(model, bad(text)),
            None => return fail(model, not_ready(RUNNING)),
        }
        let Some(action) = model.action(&action_id).cloned() else {
            return fail(model, CallError::failed("The action wasn't made."));
        };
        if unfinished(model, &action) {
            let why = model
                .rules()
                .map(|r| r.errors(&action).join(" "))
                .unwrap_or_default();
            return fail(
                model,
                bad(format!(
                    "{} isn't complete with these settings: {why}",
                    action_title(&tag)
                )),
            );
        }
        let mut tick = None;
        if let Some((vjoy, kind, id)) = vjoy_output_of(&action) {
            match claims.claimed(vjoy, kind, id) {
                None => return fail(model, vjoy_not_set_up(vjoy)),
                Some(false) => tick = Some((vjoy, kind, id)),
                Some(true) => {}
            }
        }
        let text = format!(
            "Add {} to {} {} in {}",
            action_title(&tag),
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        let step = step_of(model, text, keys, before);
        Ok((
            json!({
                "id": built.root,
                "action_id": action_id,
                "index": built.index,
                "mode": key.mode,
                "undo": true,
            }),
            step,
            tick,
        ))
    })?;
    let mut answer = answer;
    // The module file is written with the profile let go, as the Applier does.
    let mut ticked = Vec::new();
    if let Some((vjoy, kind, id)) = tick {
        if claims.claim(vjoy, kind, id) {
            ticked.push(format!("vJoy {vjoy} {} {id}", output_word(kind)));
            let tick = ApiTick {
                profile: step.profile,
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
    answer["selected"] = json!(ticked);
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

/// `bindings.set`: an action's settings, or a binding's Note or Treat as.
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
    pane_check(w)?;
    follow_profile(w);
    let (answer, step) = with_model(w, |model| {
        let action = model
            .action(&id)
            .cloned()
            .ok_or_else(|| unknown_binding(&id))?;
        let keys = model.users_of(&id);
        if keys.is_empty() {
            return Err(unknown_binding(&id));
        }
        let is_root = action.attribute("type") == Some("root");
        if (note.is_some() || treat_as.is_some()) && !is_root {
            return Err(bad(
                "A Note and Treat as belong to a binding: give the binding's id.",
            ));
        }
        if is_root && !settings.is_empty() {
            return Err(bad(
                "A binding has no settings; give one of its actions' ids.",
            ));
        }
        edit_check(model, &keys)?;
        // Treat as (04 S69-S70): checked, and confirmed when it removes actions, before
        // anything changes.
        let behavior = match &treat_as {
            None => None,
            Some(name) => {
                let (key, index) = find_binding(model, &id).ok_or_else(|| unknown_binding(&id))?;
                let wanted = treat_as_for(&key, name)?;
                let now = model
                    .input(&key)
                    .and_then(|i| i.bindings.get(index))
                    .and_then(|b| InputType::from_name(&b.behavior).ok());
                if now == Some(wanted) {
                    None
                } else {
                    let actions = model.container(&id, "actions").map_or(0, |c| c.len());
                    if actions > 0 && !confirm {
                        return Err(CallError::new(
                            format!(
                                "Treating the binding as '{name}' removes its {actions} action(s); it needs confirm: true."
                            ),
                            Code::Refused,
                        ));
                    }
                    Some((key, index, wanted))
                }
            }
        };
        let before = snapshots(model, &keys);
        let was_valid = !unfinished(model, &action);
        let mut changed = Vec::new();
        if let Some((key, index, wanted)) = &behavior {
            if let Err(e) = model.set_behavior(key, *index, *wanted) {
                put_back(model, &keys, &before);
                return Err(CallError::failed(e.to_string()));
            }
            changed.push("treat_as".to_owned());
        }
        if let Some(note) = &note {
            model.edit_action(&id, |a| set_property(a, "action-label", "string", note));
            changed.push("note".to_owned());
        }
        if !settings.is_empty() {
            match model.edit_action(&id, |a| write_settings(a, &settings)) {
                Some(Ok(names)) => changed.extend(names),
                Some(Err(text)) => {
                    put_back(model, &keys, &before);
                    return Err(bad(text));
                }
                None => {
                    put_back(model, &keys, &before);
                    return Err(not_ready(RUNNING));
                }
            }
        }
        let now = model.action(&id).cloned();
        if let Some(now) = &now {
            if was_valid && unfinished(model, now) {
                let why = model
                    .rules()
                    .map(|r| r.errors(now).join(" "))
                    .unwrap_or_default();
                put_back(model, &keys, &before);
                return Err(bad(format!(
                    "That would leave the action incomplete: {why}"
                )));
            }
        }
        let used_by = keys.len();
        let text = format!(
            "Change {} ({})",
            action_title(action.attribute("type").unwrap_or_default()),
            changed.join(", ")
        );
        let step = step_of(model, text, keys, before);
        Ok((
            json!({"id": id, "changed": changed, "used_by": used_by, "undo": true}),
            step,
        ))
    })?;
    let mut answer = answer;
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// `bindings.remove`: shared actions stay with their other users (04 S71).
pub(super) fn bindings_remove(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    pane_check(w)?;
    follow_profile(w);
    let step = with_model(w, |model| {
        let (key, index) = find_binding(model, &id).ok_or_else(|| {
            not_found(format!(
                "No binding '{id}' in the open profile (give the binding's id)."
            ))
        })?;
        let keys = vec![key.clone()];
        edit_check(model, &keys)?;
        let before = snapshots(model, &keys);
        if let Err(e) = model.remove_binding(&key, index) {
            put_back(model, &keys, &before);
            return Err(CallError::failed(e.to_string()));
        }
        model.release(std::slice::from_ref(&id));
        let text = format!(
            "Remove a binding of {} {} in {}",
            key.input_type.name(),
            key.input_id,
            key.mode
        );
        Ok(step_of(model, text, keys, before))
    })?;
    let text = finish_step(w, step);
    Ok(json!({"removed": 1, "undo": true, "text": text}))
}

/// `bindings.move`: a binding's place in its input, or an action's place in its parent.
pub(super) fn bindings_move(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let to = args.get("to").and_then(Value::as_u64).unwrap_or(0) as usize;
    let parent = text_arg(args, "parent").map(str::to_owned);
    let selector = text_arg(args, "selector").unwrap_or("actions").to_owned();
    pane_check(w)?;
    follow_profile(w);
    let step = with_model(w, |model| match &parent {
        None => {
            let (key, from) = find_binding(model, &id).ok_or_else(|| {
                not_found(format!(
                    "No binding '{id}' in the open profile (an action needs its parent)."
                ))
            })?;
            let count = model.input(&key).map_or(0, |i| i.bindings.len());
            if to >= count {
                return Err(bad(format!(
                    "The input has {count} bindings: 'to' is 0 to {}.",
                    count - 1
                )));
            }
            let keys = vec![key.clone()];
            edit_check(model, &keys)?;
            let before = snapshots(model, &keys);
            let binding = model.input(&key).map(|i| i.bindings[from].clone());
            let moved = binding.ok_or_else(|| unknown_binding(&id)).and_then(|b| {
                model
                    .remove_binding(&key, from)
                    .and_then(|()| model.insert_binding(&key, to, b))
                    .map_err(|e| CallError::failed(e.to_string()))
            });
            if let Err(e) = moved {
                put_back(model, &keys, &before);
                return Err(e);
            }
            let text = format!(
                "Move a binding of {} {} in {} to place {to}",
                key.input_type.name(),
                key.input_id,
                key.mode
            );
            Ok(step_of(model, text, keys, before))
        }
        Some(parent) => {
            let list = model.container(parent, &selector).ok_or_else(|| {
                not_found(format!("No action '{parent}' with a list '{selector}'."))
            })?;
            let from = list.iter().position(|x| *x == id).ok_or_else(|| {
                not_found(format!("The action '{id}' isn't in '{parent}' {selector}."))
            })?;
            if to >= list.len() {
                return Err(bad(format!(
                    "The list has {} actions: 'to' is 0 to {}.",
                    list.len(),
                    list.len() - 1
                )));
            }
            let keys = model.users_of(parent);
            edit_check(model, &keys)?;
            let before = snapshots(model, &keys);
            if let Err(e) = model.move_action(parent, &selector, from, to) {
                put_back(model, &keys, &before);
                return Err(CallError::failed(e.to_string()));
            }
            let text = format!("Move an action to place {to}");
            Ok(step_of(model, text, keys, before))
        }
    })?;
    let text = finish_step(w, step);
    Ok(json!({"index": to, "undo": true, "text": text}))
}
