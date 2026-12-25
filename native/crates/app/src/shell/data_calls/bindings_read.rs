// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.list`, `bindings.get` and `actions.types` (13 S71).

use super::*;

// ---- bindings: read ----------------------------------------------------------------------

/// The input of `args` a list row must match: (type, id?).
type InputFilter = Option<(InputType, Option<i64>)>;

/// The control a row belongs to, in every mode: (device, type, id).
fn control_of(key: &InputKey) -> (String, InputType, i64) {
    (key.device_id.clone(), key.input_type, key.input_id)
}

/// `bindings.list`: one row per start. With `mode`, a control that has no binding of its own
/// in that mode also lists the bindings the mode runs from its nearest parent mode that has
/// some (the engine's lookup, 16 S73), each with `inherited_from: <that mode>`; without a mode,
/// every binding is listed once, in its own mode (USER 10 a).
pub(super) fn bindings_list(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let device = device_arg(w, args)?;
    let mode = text_arg(args, "mode").map(str::to_owned);
    let input: InputFilter = match args.get("input") {
        Some(i) => Some((
            input_type_of(i["type"].as_str().unwrap_or_default())?,
            i["id"].as_i64(),
        )),
        None => None,
    };
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let listed = with_model(w, |model| {
        if let Some(mode) = &mode {
            if !model.mode_exists(mode) {
                return Err(not_found(format!("The profile has no mode '{mode}'.")));
            }
        }
        let matches = |key: &InputKey| {
            !(device.as_ref().is_some_and(|d| *d != key.device_id)
                || input.is_some_and(|(t, id)| {
                    t != key.input_type || id.is_some_and(|id| id != key.input_id)
                }))
        };
        // (input, binding index, the mode it is inherited from).
        let mut rows: Vec<(&Input, usize, Option<String>)> = Vec::new();
        match &mode {
            None => {
                for i in model.inputs().filter(|i| matches(&InputKey::of(i))) {
                    rows.extend((0..i.bindings.len()).map(|index| (i, index, None)));
                }
            }
            Some(mode) => {
                let chain: Vec<String> = model
                    .document()
                    .mode_chain(mode)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                // The mode each control takes its bindings from: the nearest in the chain
                // with one.
                let bound = |control: &(String, InputType, i64), m: &str| {
                    let (device, kind, id) = control;
                    model
                        .input(&InputKey::new(device, *kind, *id, m))
                        .is_some_and(|i| !i.bindings.is_empty())
                };
                for i in model.inputs() {
                    let key = InputKey::of(i);
                    if !matches(&key) || i.bindings.is_empty() {
                        continue;
                    }
                    let control = control_of(&key);
                    let from = chain.iter().find(|m| bound(&control, m));
                    if from != Some(&key.mode) {
                        continue;
                    }
                    let inherited = (key.mode != *mode).then(|| key.mode.clone());
                    rows.extend((0..i.bindings.len()).map(|index| (i, index, inherited.clone())));
                }
            }
        }
        let count = rows.len();
        let graph = FlowGraph::of(model.document());
        let page: Vec<Value> = rows
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(i, index, inherited)| {
                let mut row = binding_row(model, &graph, i, index);
                if let (Some(from), Some(mode)) = (inherited, &mode) {
                    row["mode"] = json!(mode);
                    row["inherited_from"] = json!(from);
                }
                row
            })
            .collect();
        Ok((count, page))
    })?;
    let (count, mut page) = listed;
    name_inputs(w, page.iter_mut());
    Ok(json!({
        "count": count,
        "truncated": offset + page.len() < count,
        "bindings": page,
    }))
}

/// `bindings.get {id}`: a binding by its start's id, with its boxes (the ones it covers, a box
/// nothing reaches any more under its binding's lane too: `FlowGraph::covered_by`) and every
/// connection among them. A box's id is not a binding's: `not_found`.
pub(super) fn bindings_get(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    let mut row = with_model(w, |model| {
        let not_a_binding = || {
            not_found(format!(
                "No binding '{id}' in the open profile (give the binding's id, its start)."
            ))
        };
        let (key, index) = start_of(model, &id).ok_or_else(not_a_binding)?;
        let input = model.input(&key).ok_or_else(not_a_binding)?;
        let graph = FlowGraph::of(model.document());
        let mut row = binding_row(model, &graph, input, index);
        let start = &input.bindings[index];
        let boxes: Vec<&Element> = graph
            .covered_by(&[start.id.as_str()])
            .iter()
            .filter_map(|b| model.action(b))
            .collect();
        let connections: Vec<Value> = start
            .connections
            .iter()
            .cloned()
            .chain(boxes.iter().flat_map(|b| flow::connections_of(b)))
            .map(|c| connection_json(&c))
            .collect();
        row["boxes"] = Value::Array(boxes.iter().map(|b| box_json(model, b)).collect());
        row["connections"] = Value::Array(connections);
        // The leaders into its gates (35 a): "whole" or "detached", the Claim one null while the
        // path has no Claim gate.
        let word = |gate: flow::Gate| {
            if start.gate_leaders.is_whole(gate) {
                "whole"
            } else {
                "detached"
            }
        };
        row["gate_leaders"] = json!({
            "mode": word(flow::Gate::Mode),
            "claim": graph.has_claim_gate(&start.id).then(|| word(flow::Gate::Claim)),
        });
        Ok(row)
    })?;
    name_inputs(w, std::iter::once(&mut row));
    Ok(row)
}

/// `actions.types`: the registry's kinds (16 S47: each declares itself), Wait listed and the
/// retired Reference not; with `details`, each kind's settings from a box made in a scratch
/// profile (never the open one), from the template alone (no start: a scratch has nothing to
/// start from).
pub(super) fn actions_types(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let only = match text_arg(args, "input") {
        Some(name) => Some(input_type_of(name)?),
        None => None,
    };
    let details = flag(args, "details");
    let vjoy = (w.vjoy_output)();
    let mut scratch = details.then(|| ProfileModel::new_in(&(w.load_context)()));
    let mut types = Vec::new();
    for kind in action_registry::all() {
        if only.is_some_and(|k| !kind.inputs.contains(&k)) {
            continue;
        }
        let can_create = vjoy || kind.tag != "map-to-vjoy";
        let declared = kind.to_json();
        let mut row = json!({
            "type": kind.tag,
            "name": kind.name,
            "inputs": kind.inputs.iter().map(|k| k.name()).collect::<Vec<_>>(),
            "points": declared["points"],
            "changes_value": kind.changes_value,
            "can_create": can_create,
            "why_not": if can_create { "" } else { "No vJoy device is set up as an output." },
        });
        if let Some(scratch) = scratch.as_mut() {
            let behavior = kind
                .inputs
                .first()
                .copied()
                .unwrap_or(InputType::JoystickButton);
            let lane = Lane {
                mode: scratch.first_mode(),
                binding: None,
            };
            let env = w.boxes.env(kind.tag, behavior);
            let made = scratch
                .add_box(kind.tag, behavior, lane, None, &env)
                .ok()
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
            }
        }
        types.push(row);
    }
    Ok(json!({"types": types}))
}
