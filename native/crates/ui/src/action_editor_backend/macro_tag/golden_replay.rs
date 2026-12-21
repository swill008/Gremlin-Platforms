// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the saved answers' replay over the typed calls (the golden steps of
//! `action_editor_backend/tests.rs`).

use super::*;

pub(super) fn arg_i64(args: &[Value], i: usize) -> Result<i64, EditorError> {
    args.get(i)
        .and_then(Value::as_i64)
        .ok_or_else(|| EditorError::WrongType(format!("argument {i} must be int")))
}

pub(super) fn arg_str(args: &[Value], i: usize) -> Result<&str, EditorError> {
    args.get(i)
        .and_then(Value::as_str)
        .ok_or_else(|| EditorError::WrongType(format!("argument {i} must be str")))
}

/// `GremlinError(text)`: Python logs the text at ERROR when it is made, and this raise stands

/// A recorded `macro_world` step (`[what, ...]`) over the world, as Python's backend
/// answered it.
pub(super) fn golden_world(w: &dyn MacroWorld, args: &[Value]) -> Result<Value, EditorError> {
    let what = arg_str(args, 0)?;
    Ok(match what {
        "label" => {
            json!(w.joystick_label(arg_str(args, 1)?, arg_str(args, 2)?, arg_i64(args, 3)?))
        }
        "logical_uid" => w
            .logical_uid(arg_str(args, 1)?, arg_i64(args, 2)?)
            .map_or(Value::Null, |u| json!(u)),
        "logical_ident" => w
            .logical_ident(arg_str(args, 1)?)
            .map_or(Value::Null, |(t, i)| json!([t, i])),
        "logical_first" => w
            .logical_first()
            .map_or(Value::Null, |(t, i, v)| json!([t, i, v])),
        "osc_rows" => Value::Array(
            w.osc_rows()
                .into_iter()
                .map(|(uid, label, t)| json!([uid, label, t]))
                .collect(),
        ),
        "first_claimed" => w
            .first_claimed()
            .map_or(Value::Null, |(v, t, i)| json!([v, t, i])),
        "key" => {
            let scan = u32::try_from(arg_i64(args, 2)?)
                .map_err(|_| EditorError::Keyboard("Invalid scan code".into()))?;
            let ext = args.get(3).is_some_and(truthy);
            match w.key(scan, ext) {
                Ok(name) => json!([name, scan, ext]),
                Err(text) => json!({ "error": text }),
            }
        }
        other => return Err(key_error(other)),
    })
}

/// A recorded new-step spec (`{"make": ...}`) as [`NewStep`].
pub(super) fn golden_new_step(spec: &Value) -> Result<NewStep, EditorError> {
    let make = spec
        .get("make")
        .and_then(Value::as_str)
        .ok_or_else(|| key_error("make"))?;
    Ok(match make {
        "create" => NewStep::Create {
            tag: spec
                .get("tag")
                .and_then(Value::as_str)
                .ok_or_else(|| key_error("tag"))?
                .to_owned(),
            fields: spec
                .get("f")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| key_error("f"))?,
        },
        "pause" => NewStep::Pause {
            duration: spec
                .get("duration")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN),
        },
        _ => NewStep::Recorded {
            token: spec
                .get("token")
                .and_then(Value::as_u64)
                .ok_or_else(|| key_error("token"))?,
        },
    })
}

/// Macro's recorded golden steps over its typed calls (`action_editor_backend/tests.rs`
/// `golden_call`); None for a name that isn't Macro's.
pub(crate) fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, EditorError>> {
    let known = matches!(
        name,
        "macro_init"
            | "macro_config"
            | "macro_read"
            | "macro_write"
            | "macro_steps"
            | "macro_insert"
            | "macro_remove"
            | "macro_move"
            | "step_read"
            | "step_write"
            | "macro_world"
            | "macro_clock"
            | "macro_ident"
            | "macro_orphaned"
            | "ident_fields"
            | "config.set"
            | "showNotification"
            | "highlight.hold"
            | "highlight.release"
            | "listener.connect"
            | "listener.disconnect"
            | "mouse_hook.acquire"
            | "mouse_hook.release"
            | "osc.add_recorder"
            | "osc.remove_recorder"
    );
    // Python's backend answered these only for a Macro editor (its `register_tag`).
    let is_macro = backend.record(handle).is_some_and(|r| r.tag == "macro");
    if !known || !is_macro {
        return None;
    }
    let answer = backend.on_editor(handle, |cx| {
        let tag = cx.backend.macro_tag()?;
        let null = |()| Value::Null;
        match name {
            "macro_init" => {
                let init = tag.init(cx);
                Ok(json!({
                    "events": init.events,
                    "timings": init.timings,
                    "holder": init.holder,
                    "min_change": num(init.settings.min_change),
                    "min_interval": num(init.settings.min_interval),
                }))
            }
            "macro_config" => {
                let s = tag.record_settings();
                Ok(json!({ "min_change": num(s.min_change), "min_interval": num(s.min_interval) }))
            }
            "macro_read" => tag.read(cx).map(|d| {
                json!({
                    "repeat_mode": d.repeat_mode,
                    "count": d.count,
                    "delay": num(d.delay),
                    "is_exclusive": d.exclusive,
                    "is_preemptive": d.preemptive,
                    "steps": d.steps,
                })
            }),
            "macro_write" => {
                let fields = args
                    .first()
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let specs = args
                    .get(1)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let expected = usize::try_from(arg_i64(args, 2)?).unwrap_or(0);
                let mut new = Vec::new();
                for spec in &specs {
                    new.push(golden_new_step(spec)?);
                }
                tag.write(cx, &fields, &new, expected).map(null)
            }
            "macro_steps" => tag
                .steps(cx)
                .map(|keys| Value::Array(keys.into_iter().map(|(k, t)| json!([k, t])).collect())),
            "macro_insert" => tag
                .insert(cx, arg_i64(args, 0)?)
                .map(|(k, t)| json!([k, t])),
            "macro_remove" => tag.remove(cx, arg_i64(args, 0)?).map(null),
            "macro_move" => tag
                .move_step(cx, arg_i64(args, 0)?, arg_i64(args, 1)?)
                .map(null),
            "step_read" => {
                let key = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                tag.step_read(cx, key)
                    .map(|(t, f)| json!({ "tag": t, "f": f }))
            }
            "step_write" => {
                let key = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                let new = args
                    .get(1)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let expected = usize::try_from(arg_i64(args, 2)?).unwrap_or(0);
                tag.step_write(cx, key, &new, expected).map(null)
            }
            "macro_world" => golden_world(tag.world(), args),
            "macro_clock" => match arg_str(args, 0)? {
                "monotonic" => Ok(num(tag.world().clock_monotonic())),
                _ => Ok(json!(tag.world().clock_monotonic_ns())),
            },
            "macro_ident" => {
                let parent = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                let kind = arg_str(args, 1)?;
                let id = args.get(2).and_then(Value::as_i64);
                Ok(json!(tag.world().identifier_make(parent, kind, id)))
            }
            "macro_orphaned" => {
                tag.orphaned(cx);
                Ok(Value::Null)
            }
            "ident_fields" => {
                let address = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                Ok(tag
                    .ident_fields(address)
                    .map_or(Value::Null, |(t, i)| json!([t, i])))
            }
            "config.set" => tag.config_set(arg_str(args, 0)?).map(null),
            "showNotification" => tag.show_notification(cx, arg_str(args, 0)?).map(null),
            "highlight.hold" | "highlight.release" => {
                tag.world()
                    .highlight(name == "highlight.hold", arg_str(args, 0)?);
                Ok(Value::Null)
            }
            "listener.connect" | "listener.disconnect" => tag
                .listener(cx, name == "listener.connect", arg_str(args, 0)?)
                .map(null),
            "mouse_hook.acquire" | "mouse_hook.release" => {
                tag.world().mouse_hook(name == "mouse_hook.acquire");
                Ok(Value::Null)
            }
            _ => {
                tag.osc_recorder(cx, name == "osc.add_recorder");
                Ok(Value::Null)
            }
        }
    });
    Some(answer.map(|a| a.unwrap_or(Value::Null)))
}
