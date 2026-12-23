// SPDX-License-Identifier: GPL-3.0-only

//! `trace.controls` and `trace.set`: the Trace tab's ticks and numbers. The trace file's size is
//! no argument or answer here: it is the option `logs/trace-max-mb` (01 S248, 13 S87).

use super::{bad, not_ready, Parts};
use crate::trace_targets::tree_devices;
use gremlin_core::control::{CallError, Code};
use gremlin_core::trace::{self, Kind, Tracer, AXIS_RATE_RANGE, AXIS_RATE_TEXT};
use gremlin_ui::backends::trace::TraceTargets;
use serde_json::{json, Map, Value};

/// The device's id as text, parsed; the id's own error otherwise.
fn device_key(text: &str) -> Result<trace::DeviceKey, CallError> {
    trace::parse_uuid(text).ok_or_else(|| bad(format!("'{text}' is not a device id (a guid).")))
}

fn id_list(set: &std::collections::BTreeSet<u32>) -> Vec<u32> {
    set.iter().copied().collect()
}

/// One device's entry: its controls with what is ticked and where each goes.
fn device_json(
    tracer: &Tracer,
    targets: &dyn TraceTargets,
    device: &gremlin_ui::trace_window::Device,
) -> Value {
    let key = trace::parse_uuid(&device.uid);
    let ticks = key.map(|k| tracer.device_ticks(k)).unwrap_or_default();
    let goes = targets.targets(&device.uid);
    let to = |kind: &str, id: i32| {
        goes.get(&(kind.to_owned(), id))
            .cloned()
            .unwrap_or_default()
    };
    json!({
        "device": device.uid,
        "name": device.name,
        "connected": true,
        "all": ticks.all,
        "oos": key.is_some_and(|k| tracer.oos_ticked(k)),
        "axes": device.axes.iter().map(|(id, label)| json!({
            "id": id, "label": label,
            "ticked": u32::try_from(*id).is_ok_and(|i| ticks.axis.contains(&i)),
            "goes_to": to("axis", *id),
        })).collect::<Vec<_>>(),
        "buttons": (1..=device.buttons).map(|id| json!({
            "id": id,
            "ticked": u32::try_from(id).is_ok_and(|i| ticks.button.contains(&i)),
            "goes_to": to("button", id),
        })).collect::<Vec<_>>(),
        "hats": (1..=device.hats).map(|id| json!({
            "id": id,
            "ticked": u32::try_from(id).is_ok_and(|i| ticks.hat.contains(&i)),
            "goes_to": to("hat", id),
        })).collect::<Vec<_>>(),
    })
}

/// A device that has trace settings but is not plugged in: its name (by the one rule, never
/// empty), when the history last saw it, and its settings.
fn absent_json(
    tracer: &Tracer,
    key: trace::DeviceKey,
    name: &str,
    last_seen: Option<&str>,
) -> Value {
    let ticks = tracer.device_ticks(key);
    json!({
        "device": trace::uuid_text(key),
        "name": name,
        "connected": false,
        "last_seen": last_seen,
        "all": ticks.all,
        "oos": tracer.oos_ticked(key),
        "ticked": {
            "axis": id_list(&ticks.axis),
            "button": id_list(&ticks.button),
            "hat": id_list(&ticks.hat),
        },
    })
}

/// The `trace.controls` answer for `only` (a device) or every device.
fn controls_answer(p: &Parts, only: Option<trace::DeviceKey>) -> Result<Value, CallError> {
    let targets = p
        .targets
        .as_ref()
        .ok_or_else(|| not_ready("The device list"))?;
    let connected = targets.connected_devices();
    let mut devices: Vec<Value> = Vec::new();
    for device in &connected {
        if only.is_none() || only == trace::parse_uuid(&device.uid) {
            devices.push(device_json(&p.tracer, targets.as_ref(), device));
        }
    }
    // The tree's own list: the unplugged devices with settings, named by the one rule.
    let name_of = |uid: &str| {
        p.engine
            .as_ref()
            .map_or_else(String::new, |engine| engine.device_shown_name(uid))
    };
    let tree = tree_devices(
        &p.tracer,
        connected
            .iter()
            .map(|d| (d.uid.clone(), d.name.clone()))
            .collect(),
        &name_of,
    );
    let absent = |only: Option<trace::DeviceKey>| {
        tree.iter()
            .filter(|d| !d.connected)
            .filter_map(|d| {
                let key = trace::parse_uuid(&d.uid)?;
                (only.is_none() || only == Some(key))
                    .then(|| absent_json(&p.tracer, key, &d.name, d.last_seen.as_deref()))
            })
            .collect::<Vec<Value>>()
    };
    if only.is_none() {
        devices.extend(absent(None));
    } else if devices.is_empty() {
        if let Some(key) = only {
            let found = absent(Some(key));
            if !found.is_empty() {
                devices.extend(found);
            } else {
                return Err(CallError::new(
                    "That device isn't connected and has no trace ticks (devices lists them).",
                    Code::NotFound,
                ));
            }
        }
    }
    let rows: Map<String, Value> = p
        .tracer
        .categories()
        .into_iter()
        .map(|c| (c.name, json!(c.ticked)))
        .collect();
    Ok(json!({
        "tracing": p.tracer.enabled(),
        "devices": devices,
        "rows": rows,
        "axis_rate": p.tracer.axis_rate(),
        "keep_on": p.tracer.keep_on(),
        "file": p.tracer.file_path().map(|f| f.display().to_string()).unwrap_or_default(),
        "file_size": p.tracer.file_size(),
    }))
}

pub(super) fn trace_controls(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let only = match args.get("device").and_then(Value::as_str) {
        Some(text) => Some(device_key(text)?),
        None => None,
    };
    controls_answer(p, only)
}

/// `{"<guid>": bool}` checked: every key a device the program knows (connected or ticked).
fn device_flags(
    p: &Parts,
    args: &Map<String, Value>,
    name: &str,
) -> Result<Vec<(trace::DeviceKey, bool)>, CallError> {
    let Some(value) = args.get(name) else {
        return Ok(Vec::new());
    };
    let Some(map) = value.as_object() else {
        return Err(bad(format!(
            "{name} is an object {{\"<guid>\": true|false}}."
        )));
    };
    let mut out = Vec::new();
    for (text, on) in map {
        let key = device_key(text)?;
        let on = on
            .as_bool()
            .ok_or_else(|| bad(format!("{name}: '{text}' is true or false.")))?;
        known_device(p, key, text)?;
        out.push((key, on));
    }
    Ok(out)
}

/// The device is connected or already has ticks; otherwise `not_found`.
fn known_device(p: &Parts, key: trace::DeviceKey, text: &str) -> Result<(), CallError> {
    let connected = p.targets.as_ref().is_some_and(|t| {
        t.connected_devices()
            .iter()
            .any(|d| trace::parse_uuid(&d.uid) == Some(key))
    });
    if connected || p.tracer.settings_devices().contains(&key) {
        Ok(())
    } else {
        Err(CallError::new(
            format!("No device {text} is connected (trace.controls lists them)."),
            Code::NotFound,
        ))
    }
}

fn kind_of(text: &str) -> Option<Kind> {
    match text {
        "axis" => Some(Kind::Axis),
        "button" => Some(Kind::Button),
        "hat" => Some(Kind::Hat),
        _ => None,
    }
}

pub(super) fn trace_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    // Everything is checked before anything is applied.
    let devices = device_flags(p, args, "devices")?;
    let oos = device_flags(p, args, "oos")?;
    let mut controls: Vec<(trace::DeviceKey, Kind, u32, bool)> = Vec::new();
    match args.get("controls") {
        None => {}
        Some(Value::Array(list)) => {
            for item in list {
                let device = item
                    .get("device")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("controls: each has a device (guid)."))?;
                let key = device_key(device)?;
                known_device(p, key, device)?;
                let kind = item
                    .get("kind")
                    .and_then(Value::as_str)
                    .and_then(kind_of)
                    .ok_or_else(|| bad("controls: kind is axis, button or hat."))?;
                let id = item
                    .get("id")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| bad("controls: id is a whole number."))?;
                let on = item
                    .get("on")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| bad("controls: on is true or false."))?;
                controls.push((key, kind, id, on));
            }
        }
        Some(_) => return Err(bad("controls is a list.")),
    }
    let mut rows: Vec<(String, bool)> = Vec::new();
    match args.get("rows") {
        None => {}
        Some(Value::Object(map)) => {
            let known: Vec<String> = p.tracer.categories().into_iter().map(|c| c.name).collect();
            for (name, on) in map {
                if !known.contains(name) {
                    return Err(bad(format!(
                        "There's no trace row '{name}'. Choose one of: {}.",
                        known.join(", ")
                    )));
                }
                let on = on
                    .as_bool()
                    .ok_or_else(|| bad(format!("rows: '{name}' is true or false.")))?;
                rows.push((name.clone(), on));
            }
        }
        Some(_) => return Err(bad("rows is an object.")),
    }
    let axis_rate = args.get("axis_rate").and_then(Value::as_f64);
    if let Some(rate) = axis_rate {
        let (low, high) = AXIS_RATE_RANGE;
        if rate < low || rate > high {
            return Err(bad(AXIS_RATE_TEXT));
        }
    }
    // Applied in the order devices, controls, oos, rows, numbers, keep_on.
    for (key, on) in &devices {
        p.tracer.set_device(*key, *on);
    }
    for (key, kind, id, on) in &controls {
        p.tracer.set_tick(*key, *kind, *id, *on);
    }
    for (key, on) in &oos {
        p.tracer.set_oos(*key, *on);
    }
    for (name, on) in &rows {
        p.tracer.set_category(name, *on);
    }
    if let Some(rate) = axis_rate {
        let why = p.tracer.set_axis_rate(rate);
        if !why.is_empty() {
            return Err(bad(why));
        }
    }
    if let Some(on) = args.get("keep_on").and_then(Value::as_bool) {
        p.tracer.set_keep_on(on);
    }
    controls_answer(p, None)
}
