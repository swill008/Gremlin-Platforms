// SPDX-License-Identifier: GPL-3.0-only

//! `window.key`, `window.click`, `window.drag`, `window.resize` and `window.set`, and the details
//! of `window.read`.

use gremlin_core::pyfloat::python_float;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::keys::{button_bit, fmt_num, parse_keys, target_of};
use super::seam::{done, find, item_at, point_of, text_arg, tree_of, Done, Seam};
use super::tree::{detail_rows, label};
use super::{bad, class, err, DRAG_STEPS, FRESH_GAP_MS, STEP_GAP_MS};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::{CallError, Item};

pub(super) fn key_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.key", program)?;
    let keys = parse_keys(args.get("keys").and_then(Value::as_str).unwrap_or(""))?;
    if let Some(name) = args.get("item").and_then(Value::as_str) {
        if !pytext::strip(name).is_empty() {
            let (id, _, _) = item_at(seam, &win, name)?;
            seam.activate(win.ptr);
            seam.focus_item(id);
        }
    }
    seam.activate(win.ptr);
    for k in &keys {
        seam.key(win.ptr, k, true);
        seam.key(win.ptr, k, false);
    }
    let focused = match seam.items(win.ptr) {
        Some(tree) => seam
            .focused_id(win.ptr)
            .and_then(|id| tree.find(id).map(|(it, up)| label(it, &up)))
            .unwrap_or_default(),
        None => String::new(),
    };
    let names: Vec<String> = keys.into_iter().map(|k| k.name).collect();
    let log = format!(
        "Pressed keys {} in {}",
        cw::q(&names.join(" ")),
        cw::q(&win.title)
    );
    done(json!({"keys": names, "focused": focused}), Some(log))
}

pub(super) fn click_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.click", program)?;
    let target = target_of(args.get("at").unwrap_or(&Value::Null), "window.click", "at")?;
    let button = button_bit(args.get("button").unwrap_or(&Value::Null))?;
    let count = match args.get("count") {
        None | Some(Value::Null) => 1,
        Some(v) => match v.as_i64() {
            Some(n @ 1..=2) => n,
            _ => return Err(bad("window.click count is 1 or 2.".into())),
        },
    };
    let ((x, y), shown) = point_of(seam, &win, &target)?;
    for n in 0..count {
        let gap = if n == 0 { FRESH_GAP_MS } else { STEP_GAP_MS };
        seam.mouse(win.ptr, 0, x, y, button, button, gap);
        seam.mouse(win.ptr, 1, x, y, button, 0, STEP_GAP_MS);
    }
    let log = format!("Clicked {} in {}", cw::q(&shown), cw::q(&win.title));
    done(
        json!({"clicked": shown, "at": [fmt_json(x), fmt_json(y)]}),
        Some(log),
    )
}

pub(super) fn fmt_json(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

pub(super) fn drag_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.drag", program)?;
    let from = target_of(
        args.get("from").unwrap_or(&Value::Null),
        "window.drag",
        "from",
    )?;
    let to = target_of(args.get("to").unwrap_or(&Value::Null), "window.drag", "to")?;
    let button = button_bit(args.get("button").unwrap_or(&Value::Null))?;
    let ((x0, y0), from_text) = point_of(seam, &win, &from)?;
    let ((x1, y1), to_text) = point_of(seam, &win, &to)?;
    seam.mouse(win.ptr, 0, x0, y0, button, button, FRESH_GAP_MS);
    for i in 1..=DRAG_STEPS {
        let f = f64::from(i) / f64::from(DRAG_STEPS);
        let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
        seam.mouse(win.ptr, 2, x, y, button, button, STEP_GAP_MS);
    }
    seam.mouse(win.ptr, 1, x1, y1, button, 0, STEP_GAP_MS);
    let log = format!(
        "Dragged from {} to {} in {}",
        cw::q(&from_text),
        cw::q(&to_text),
        cw::q(&win.title)
    );
    done(
        json!({"from": [fmt_json(x0), fmt_json(y0)], "to": [fmt_json(x1), fmt_json(y1)]}),
        Some(log),
    )
}

fn size_arg(args: &Value, key: &str) -> Result<i32, CallError> {
    match args.get(key).and_then(Value::as_i64) {
        Some(n @ 1..=10000) => Ok(n as i32),
        Some(_) => Err(bad(format!("window.resize {key} is 1-10000."))),
        None => Err(bad(format!("window.resize needs {key}."))),
    }
}

pub(super) fn resize_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.resize", program)?;
    let (w, h) = (size_arg(args, "width")?, size_arg(args, "height")?);
    let (width, height) = seam.resize(win.ptr, w, h).ok_or_else(|| {
        err(
            format!("{} closed before the call.", cw::q(&win.title)),
            "not_found",
        )
    })?;
    let log = format!("Resized {} to {width}x{height}", cw::q(&win.title));
    done(json!({"width": width, "height": height}), Some(log))
}

/// The `window.set` kind of an item (1 combo box, 2 spin box, 3 slider, 4 tab bar, 5 range slider).
pub fn set_kind(item: &Item) -> Option<i32> {
    [
        (class::COMBO_BOX, 1),
        (cw::class::SPIN_BOX, 2),
        (class::SLIDER, 3),
        (class::TAB_BAR, 4),
        (class::RANGE_SLIDER, 5),
    ]
    .into_iter()
    .find(|(bit, _)| item.classes & bit != 0)
    .map(|(_, k)| k)
}

pub(super) fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), fmt_num),
        other => other.to_string(),
    }
}

/// A range slider's value: `[low, high]` or the text `low..high`; finite numbers.
fn range_pair(v: &Value) -> Option<(f64, f64)> {
    let ok = |f: f64| f.is_finite().then_some(f);
    match v {
        Value::Array(a) if a.len() == 2 => Some((ok(a[0].as_f64()?)?, ok(a[1].as_f64()?)?)),
        Value::String(s) => {
            let (l, h) = s.split_once("..")?;
            Some((ok(python_float(l.trim())?)?, ok(python_float(h.trim())?)?))
        }
        _ => None,
    }
}

pub(super) fn set_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.set", program)?;
    let name = text_arg(args, "item", "window.set")?;
    let value = match args.get("value") {
        None | Some(Value::Null) => return Err(bad("window.set needs value.".into())),
        Some(v) => v.clone(),
    };
    let (id, shown, _) = item_at(seam, &win, name)?;
    let tree = tree_of(seam, &win)?;
    let kind = tree
        .find(id)
        .and_then(|(it, _)| set_kind(it))
        .ok_or_else(|| {
            err(
                format!(
                    "{} isn't a combo box, spin box, slider or tab bar.",
                    cw::q(&shown)
                ),
                "refused",
            )
        })?;
    let (text, number, by_index) = match (kind, &value) {
        (5, v) => match range_pair(v) {
            Some((low, high)) if low <= high => (json!([low, high]).to_string(), low, false),
            _ => {
                return Err(bad(format!(
                    "{} takes a low and a high number: [low, high] or \"low..high\" (low not above high).",
                    cw::q(&shown)
                )))
            }
        },
        (1 | 4, Value::Number(n)) => match n.as_u64() {
            Some(i) => (String::new(), i as f64, true),
            None => {
                return Err(bad(format!(
                    "{} takes an entry's text or its index (0 up).",
                    cw::q(&shown)
                )))
            }
        },
        (1 | 4, Value::String(s)) => (s.clone(), 0.0, false),
        (2 | 3, Value::Number(n)) => (String::new(), n.as_f64().unwrap_or(0.0), false),
        (2 | 3, Value::String(s)) => match python_float(s) {
            Some(f) if f.is_finite() => (String::new(), f, false),
            _ => return Err(bad(format!("{} takes a number.", cw::q(&shown)))),
        },
        _ => return Err(bad(format!("{} takes a text or a number.", cw::q(&shown)))),
    };
    let answer = seam
        .set_value(id, kind, &text, number, by_index)
        .ok_or_else(|| {
            err(
                format!("{} closed before the call.", cw::q(&shown)),
                "not_found",
            )
        })?;
    if answer.get("missing").and_then(Value::as_bool) == Some(true) {
        return Err(err(
            format!(
                "{} isn't in {} in {}.",
                cw::q(&value_text(&value)),
                cw::q(&shown),
                cw::q(&win.title)
            ),
            "not_found",
        ));
    }
    let now = answer.get("value").cloned().unwrap_or(Value::Null);
    let log = format!(
        "Set {} to {} in {}",
        cw::q(&shown),
        cw::q(&value_text(&now)),
        cw::q(&win.title)
    );
    done(json!({"value": now}), Some(log))
}

/// 13 S42 (D-13-FLOW-READ): `window.read` on the Binding Flow Editor (window key `flowEditor`)
/// also answers `flowEditor`, the chart JSON parsed, read from the editor's one owner. Other
/// windows' answers are unchanged.
pub(super) fn add_flow_chart(
    seam: &dyn Seam,
    win: &super::seam::WinInfo,
    result: &mut Value,
) -> Result<(), CallError> {
    if win.key != "flowEditor" {
        return Ok(());
    }
    let chart = seam
        .flow_chart_json(win.ptr)
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .ok_or_else(|| {
            err(
                format!("{} has no chart to read.", cw::q(&win.title)),
                "failed",
            )
        })?;
    result["flowEditor"] = chart;
    Ok(())
}

pub(super) fn read_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let win = find(seam, args, "window.read", program)?;
    let tree = tree_of(seam, &win)?;
    let focused = seam
        .focused_id(win.ptr)
        .and_then(|id| tree.find(id).map(|(it, up)| label(it, &up)))
        .unwrap_or_default();
    let (x, y, width, height) = seam.geometry(win.ptr).unwrap_or((0, 0, 0, 0));
    let mut result = json!({
        "title": win.title,
        "items": detail_rows(&tree),
        "geometry": {"x": x, "y": y, "width": width, "height": height},
        "focused": focused,
    });
    add_flow_chart(seam, &win, &mut result)?;
    done(result, None)
}
