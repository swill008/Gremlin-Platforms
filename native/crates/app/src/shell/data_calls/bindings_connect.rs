// SPDX-License-Identifier: GPL-3.0-only

//! `bindings.connect` and `bindings.disconnect` (13 S187, S188): one connection drawn or
//! removed as the Binding Flow Editor does, through the model's own edits (`connect`,
//! `connect_at`, `add_box_after`, `move_connection`, `disconnect`), each one step of the API's
//! journal. The checks are the model's (16 S24: a loop with no Wait box; a type a box doesn't
//! take): their sentence is the answer, with code `refused`. A box a disconnect leaves with
//! nothing reaching it stays, through Undo and Redo too (13 S188; 16 S8).

use super::*;

/// How a start or box is named in a step's text.
fn end_name(model: &ProfileModel, id: &str) -> String {
    if let Some((key, _)) = start_of(model, id) {
        return format!(
            "the binding of {} {} in {}",
            key.input_type.name(),
            key.input_id,
            key.mode
        );
    }
    model
        .action(id)
        .map(box_name)
        .unwrap_or_else(|| id.to_owned())
}

/// The out point of `from`: the one named, else a start's `out` or a box's only point
/// (13 S187); a box with more is `bad_args` naming them.
fn point_of(model: &ProfileModel, from: &str, point: Option<&str>) -> Result<String, CallError> {
    if let Some(point) = point {
        return Ok(point.to_owned());
    }
    let points: Vec<String> = model.points_of(from).into_iter().map(|(p, _)| p).collect();
    match points.as_slice() {
        [] => Ok(OUT.to_owned()),
        [one] => Ok(one.clone()),
        more => Err(bad(format!("Name the point: {}.", more.join(", ")))),
    }
}

/// What a connection from `from` passes: a box's points' own type when its kind declares one
/// (a Tempo's points pass a button), else what the box (or a start, by its Treat as) works as.
fn arriving_type(model: &ProfileModel, from: &str) -> Option<InputType> {
    let declared = model
        .action(from)
        .and_then(|a| a.attribute("type"))
        .and_then(action_registry::get)
        .and_then(|d| d.point_type);
    declared.or_else(|| model.input_type_of(from))
}

/// A start's or a box's id that is in the open profile.
fn known(model: &ProfileModel, id: &str) -> bool {
    start_of(model, id).is_some() || model.action(id).is_some()
}

/// `bindings.connect {from, point?, to?, action?, order?}`: exactly one of `to` (a box) and
/// `action` (a new box, made as `bindings.add` makes it, in the same step) names the end;
/// `order` is its place among the point's connections, from 1 (default last). Answers {id
/// (the connection's), box? (the new box's), changed, undo: true}.
pub(super) fn bindings_connect(w: &World, args: &Map<String, Value>) -> Result<Value, CallError> {
    let from = text_arg(args, "from").unwrap_or_default().to_owned();
    let point = text_arg(args, "point").map(str::to_owned);
    let to = text_arg(args, "to").map(str::to_owned);
    let order = args
        .get("order")
        .and_then(Value::as_u64)
        .map(|o| u32::try_from(o).unwrap_or(u32::MAX));
    let new_box = match (args.get("action"), &to) {
        (Some(action), None) => {
            let (tag, kind, settings) = new_box_args(action)?;
            if tag == "map-to-vjoy" && !(w.vjoy_output)() {
                return Err(not_ready("No vJoy device is set up as an output."));
            }
            // The type the new box gets is what arrives from `from` (the model makes it for
            // that type): read in a short first lend, then the env is asked with the profile
            // let go (R7), then the second lend writes.
            let arriving = with_model(w, |model| Ok(arriving_type(model, &from)))?;
            let input = arriving
                .or_else(|| kind.inputs.first().copied())
                .unwrap_or(InputType::JoystickButton);
            let env = w.boxes.env(&tag, input);
            Some((tag, settings, env))
        }
        (None, Some(_)) => None,
        _ => {
            return Err(bad(
                "Give exactly one of to (a box) and action (a new box).",
            ))
        }
    };
    follow_profile(w);
    let claims = Arc::clone(&w.claims);
    let (answer, step, tick) = with_model(w, |model| {
        edit_check(model)?;
        if !known(model, &from) {
            return Err(unknown_binding(&from));
        }
        if let Some(to) = to.as_deref().filter(|to| model.action(to).is_none()) {
            return Err(not_found(format!("No box '{to}' in the open profile.")));
        }
        let point = point_of(model, &from, point.as_deref())?;
        let to_name = match (&to, &new_box) {
            (Some(to), _) => end_name(model, to),
            (None, Some((tag, _, _))) => format!("a new {}", shown_name(tag)),
            (None, None) => String::new(),
        };
        let text = format!("Connect {} to {to_name}", end_name(model, &from));
        let ((connection, made, tick), step) =
            recorded(model, text, |model| match (&to, new_box) {
                (Some(to), _) => {
                    let connection = match order {
                        Some(order) => model.connect_at(&from, &point, to, order),
                        None => model.connect(&from, &point, to),
                    }
                    .map_err(refusal_error)?;
                    Ok((connection, None, None))
                }
                (None, Some((tag, settings, env))) => {
                    let (made, connection) = model
                        .add_box_after(&from, &point, &tag, &env)
                        .map_err(refusal_error)?;
                    // Its own start, then the caller's settings (L5).
                    w.boxes.start(model, &made);
                    let tick = fill_new_box(model, claims.as_ref(), &made, &settings)?;
                    if let Some(order) = order {
                        // The new connection is last on its point: moved earlier to `order`.
                        let count = model
                            .points_of(&from)
                            .into_iter()
                            .find(|(p, _)| *p == point)
                            .map_or(1, |(_, n)| n);
                        for _ in order.max(1)..count {
                            model
                                .move_connection(&connection, true)
                                .map_err(refusal_error)?;
                        }
                    }
                    Ok((connection, Some(made), tick))
                }
                (None, None) => Err(bad(
                    "Give exactly one of to (a box) and action (a new box).",
                )),
            })?;
        let mut answer = json!({"id": connection, "changed": ["connection"], "undo": true});
        if let Some(made) = made {
            answer["box"] = json!(made);
            answer["changed"] = json!(["connection", "box"]);
        }
        Ok((answer, step, tick))
    })?;
    let mut answer = answer;
    if tick.is_some() {
        answer["selected"] = json!(select_tick(w, step.profile, tick));
    }
    answer["undo"] = json!(keeps(&step));
    answer["text"] = json!(finish_step(w, step));
    Ok(answer)
}

/// The connection with this id, from a start or a box.
fn connection_by_id(model: &ProfileModel, id: &str) -> Option<BoxConnection> {
    let from_starts = model
        .inputs()
        .flat_map(|i| i.bindings.iter())
        .flat_map(|b| b.connections.iter())
        .find(|c| c.id == id)
        .cloned();
    from_starts.or_else(|| {
        model
            .library()
            .iter()
            .flat_map(flow::connections_of)
            .find(|c| c.id == id)
    })
}

/// `bindings.disconnect {id}`: removes one connection; the boxes it joined stay, one nothing
/// reaches any more too (13 S188). Answers {id, changed, undo: true}.
pub(super) fn bindings_disconnect(
    w: &World,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let id = text_arg(args, "id").unwrap_or_default().to_owned();
    follow_profile(w);
    let step = with_model(w, |model| {
        edit_check(model)?;
        let connection = connection_by_id(model, &id).ok_or_else(|| {
            not_found(format!(
                "No connection '{id}' in the open profile (bindings.get lists them)."
            ))
        })?;
        let text = format!(
            "Disconnect {} from {}",
            end_name(model, &connection.from),
            end_name(model, &connection.to)
        );
        recorded(model, text, |model| {
            model.disconnect(&id).map_err(refusal_error)
        })
        .map(|((), step)| step)
    })?;
    let undo = keeps(&step);
    let text = finish_step(w, step);
    Ok(json!({"id": id, "changed": ["connection"], "undo": undo, "text": text}))
}
