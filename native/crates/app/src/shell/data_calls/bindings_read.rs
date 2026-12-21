// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.list`, `bindings.get` and `actions.types`.

use super::*;

// ---- bindings: read ----------------------------------------------------------------------

/// `bindings.list`.
pub(super) fn bindings_list(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let device = text_arg(args, "device").map(gremlin_core::profile_model::normalize_uuid);
    let mode = text_arg(args, "mode").map(str::to_owned);
    let input = match args.get("input") {
        Some(i) => Some((
            input_type_of(i["type"].as_str().unwrap_or_default())?,
            i["id"].as_i64(),
        )),
        None => None,
    };
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    with_model(w, |model| {
        if let Some(mode) = &mode {
            if !model.mode_exists(mode) {
                return Err(not_found(format!("The profile has no mode '{mode}'.")));
            }
        }
        let mut rows = Vec::new();
        for i in model.inputs() {
            let key = InputKey::of(i);
            if device.as_ref().is_some_and(|d| *d != key.device_id)
                || mode.as_ref().is_some_and(|m| *m != key.mode)
                || input.is_some_and(|(t, id)| {
                    t != key.input_type || id.is_some_and(|id| id != key.input_id)
                })
            {
                continue;
            }
            for index in 0..i.bindings.len() {
                rows.push((i, index));
            }
        }
        let count = rows.len();
        let page: Vec<Value> = rows
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(i, index)| binding_row(model, i, index))
            .collect();
        Ok(json!({
            "count": count,
            "truncated": offset + page.len() < count,
            "bindings": page,
        }))
    })
}

/// `bindings.get`.
pub(super) fn bindings_get(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    with_model(w, |model| {
        let (key, index) = find_binding_holding(model, &id).ok_or_else(|| unknown_binding(&id))?;
        let input = model.input(&key).ok_or_else(|| unknown_binding(&id))?;
        let mut row = binding_row(model, input, index);
        let root = &input.bindings[index].root_action;
        let tree: Vec<Value> = model
            .action(root)
            .map(|r| walk_actions(model.document(), r))
            .unwrap_or_default()
            .into_iter()
            .map(|a| action_json(model, a, true))
            .collect();
        row["tree"] = Value::Array(tree);
        Ok(row)
    })
}

/// `actions.types`: the plugin table, and each type's settings from one made in a scratch
/// profile (never the open one).
pub(super) fn actions_types(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let only = match text_arg(args, "input") {
        Some(name) => Some(input_type_of(name)?),
        None => None,
    };
    let details = flag(args, "details");
    let vjoy = (w.vjoy_output)();
    let mut scratch = details.then(|| ProfileModel::new_in(&(w.load_context)()));
    let mut types = Vec::new();
    for (tag, name, kinds) in gremlin_actions::plugin_table::PLUGINS {
        if only.is_some_and(|k| !kinds.contains(&k)) {
            continue;
        }
        let can_create = vjoy || *tag != "map-to-vjoy";
        let mut row = json!({
            "type": tag,
            "name": name,
            "inputs": kinds.iter().map(|k| k.name()).collect::<Vec<_>>(),
            "can_create": can_create,
            "why_not": if can_create { "" } else { "No vJoy device is set up as an output." },
        });
        if let Some(scratch) = scratch.as_mut() {
            let behavior = kinds.first().copied().unwrap_or(InputType::JoystickButton);
            let made = scratch
                .create_action(tag, behavior, None, false, &(w.env_for)(tag, behavior))
                .and_then(|id| scratch.action(&id).cloned());
            if let Some(action) = made {
                let fields: Vec<Value> = action
                    .elements()
                    .filter(|e| e.tag == "property")
                    .map(|p| {
                        json!({
                            "name": p.child("name").and_then(Element::text),
                            "type": p.attribute("type"),
                            "default": p.child("value").and_then(Element::text),
                        })
                    })
                    .collect();
                row["settings"] = Value::Array(fields);
                row["settable"] = json!(!holds_actions(&action));
            }
        }
        types.push(row);
    }
    Ok(json!({"types": types}))
}

/// The type holds other actions (Chain, Condition, Tempo...): not made by `bindings.add`
/// in batch 1 (answer 6a). Read from a made action's containers, not a list of tags.
pub(super) fn holds_actions(action: &Element) -> bool {
    action
        .elements()
        .any(|e| e.tag != "input" && is_container(e))
        || action.attribute("type") == Some("root")
}
