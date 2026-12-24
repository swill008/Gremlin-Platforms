// SPDX-License-Identifier: GPL-3.0-only

//! Reading an axis back from the open profile for the Sensitivity window (PACK-SENS piece
//! B; the read functions `c_read`, `_ours`, `_read_curve`, `_left_out_names`, `_sens_adv`
//! and `_sens_data`; 05 S157, S160): the window's pieces on the axis's binding (found by
//! `SummaryView::recognise` over the input's starts and their connections, 16 S2), each slot
//! as Basic values or an Advanced curve copy, the other boxes the window leaves out, and the
//! device's axes.

use gremlin_actions::math::{clamp_curvature, clamp_output_range};
use gremlin_core::action_registry::shown_name;
use gremlin_core::binding_summary::{InputName, Shape, SummaryView};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::{normalize_uuid, InputKey, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Map, Value};

use super::{kind_word, Button, SensitivityRust};
use crate::action_editor_backend::response_curve::{fill, read_data_as_stored};
use crate::action_editors::curve::{Curve, Kind};
use crate::binding_pages::control_layout::parse_parent;
use crate::editor_error::EditorError;

/// What the window reads of one axis's binding.
struct Analysis {
    has: bool,
    normal: Option<Value>,
    precision: Option<Value>,
    button: Option<Button>,
    works: &'static str,
    left_out: Vec<String>,
}

impl Analysis {
    fn empty() -> Self {
        Analysis {
            has: false,
            normal: None,
            precision: None,
            button: None,
            works: "held",
            left_out: Vec::new(),
        }
    }
}

/// `util.read_property`'s text of an action's property.
fn prop(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

fn tag_of(action: &Element) -> &str {
    action.attribute("type").unwrap_or("")
}

/// `_ours(real)`: the start whose first connection leads to the window's pieces (and what
/// they are), else the first start and None.
fn find_ours<'a>(
    view: &SummaryView<'a>,
    model: &'a ProfileModel,
    key: &InputKey,
    facts: Option<&dyn UsageFacts>,
    input_name: InputName<'_>,
) -> (Option<usize>, Option<Shape<'a>>) {
    let Some(input) = model.input(key) else {
        return (None, None);
    };
    if let Some(facts) = facts {
        for (index, start) in input.bindings.iter().enumerate() {
            if let Some(found) = view.recognise(facts, start, input_name) {
                return (Some(index), Some(found));
            }
        }
    }
    ((!input.bindings.is_empty()).then_some(0), None)
}

/// `changes_axis_value()` of an action: it changes the value it passes on or sends.
fn changes_axis_value(action: &Element) -> bool {
    match tag_of(action) {
        "axis-sensitivity" | "dual-axis-deadzone" | "merge-axis" | "response-curve"
        | "split-axis" => true,
        // Relative mode sends a position built up from the value (S153).
        "map-to-vjoy" | "map-to-logical-device" => prop(action, "axis-mode")
            .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("relative")),
        _ => false,
    }
}

/// `_sens_changers(action)`: names of the boxes reached from `from` (a start or a box, itself
/// included) that change the axis value, in the order a press reaches them.
fn changers(view: &SummaryView<'_>, from: &str, out: &mut Vec<String>) {
    for id in view.graph().reach(&[from]) {
        let Some(action) = view.box_of(&id) else {
            continue;
        };
        if changes_axis_value(action) {
            let tag = tag_of(action);
            out.push(if tag.is_empty() {
                "Action".to_owned()
            } else {
                shown_name(tag)
            });
        }
    }
}

/// The id of a box.
fn box_id(action: &Element) -> &str {
    action.attribute("id").unwrap_or_default()
}

/// `_left_out_names`: what the axis does besides the window's pieces, by name: the boxes of
/// its other connections (after the pieces, and beside them) and what they reach; every other
/// start's boxes whole.
fn left_out_names(
    view: &SummaryView<'_>,
    model: &ProfileModel,
    key: &InputKey,
    ours: &(Option<usize>, Option<Shape<'_>>),
) -> Vec<String> {
    let Some(input) = model.input(key) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    let mut note = |from: &str| {
        let mut found = Vec::new();
        changers(view, from, &mut found);
        for name in found {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    };
    for (index, start) in input.bindings.iter().enumerate() {
        match &ours.1 {
            Some(found) if ours.0 == Some(index) => found
                .others
                .iter()
                .chain(&found.beside)
                .for_each(|other| note(box_id(other))),
            _ => note(&start.id),
        }
    }
    names
}

/// `_read_curve(action)`: one slot read back, Basic values or an Advanced copy to edit.
fn read_curve(action: &Element) -> Result<Value, EditorError> {
    if tag_of(action) == "response-curve" {
        let (curve, deadzone) = read_data_as_stored(action)?;
        return Ok(json!({"kind": "advanced", "adv": adv_of_curve(&curve, &deadzone)}));
    }
    let int = |name: &str, default: i64| {
        prop(action, name)
            .and_then(|text| text.trim().parse::<i64>().ok())
            .unwrap_or(default)
    };
    // `AxisSensitivityData._from_xml`: an unknown shape or gentle end reads as the default,
    // and out-of-range numbers are set to the nearest end (S151).
    let word = |name: &str, known: [&str; 2], default: &str| {
        prop(action, name)
            .filter(|text| known.contains(&text.as_str()))
            .unwrap_or_else(|| default.to_owned())
    };
    Ok(json!({
        "kind": "basic",
        "shape": word("shape", ["center", "one-end"], "center"),
        "gentle_end": word("gentle-end", ["start", "end"], "start"),
        "curvature": clamp_curvature(int("curvature", 0) as f64),
        "output_range": clamp_output_range(int("output-range", 100) as f64),
    }))
}

/// `_sens_float`: a number, or "nan" / "inf" / "-inf".
fn sens_float(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or_else(
        || {
            Value::String(
                if value.is_nan() {
                    "nan"
                } else if value > 0.0 {
                    "inf"
                } else {
                    "-inf"
                }
                .to_owned(),
            )
        },
        Value::Number,
    )
}

fn point_json(x: f64, y: f64) -> Value {
    Value::Array(vec![sens_float(x), sens_float(y)])
}

/// `_sens_adv(data)`: a private Response Curve as the window's rules hold an Advanced curve.
pub(crate) fn adv_of_curve(curve: &Curve, deadzone: &[f64; 4]) -> Value {
    let points: Vec<Value> = if curve.kind == Kind::CubicBezierSpline {
        // As the data's XML lists them: handle, knot, handle.
        curve
            .knots
            .iter()
            .flat_map(|knot| {
                knot.left
                    .iter()
                    .chain(Some(&knot.center))
                    .chain(knot.right.iter())
                    .map(|p| point_json(p.x.v, p.y.v))
                    .collect::<Vec<_>>()
            })
            .collect()
    } else {
        curve
            .points
            .iter()
            .map(|p| point_json(p.x.v, p.y.v))
            .collect()
    };
    json!({
        "deadzone": deadzone.iter().map(|v| sens_float(*v)).collect::<Vec<_>>(),
        "kind": kind_word(curve.kind),
        "points": points,
        "symmetric": curve.is_symmetric(),
    })
}

/// A number of the window's JSON as `float()` reads it: a number, or "nan" / "inf".
fn float_of(value: &Value) -> Result<f64, EditorError> {
    match value {
        Value::Number(n) => Ok(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => match text.trim().to_lowercase().as_str() {
            "nan" => Ok(f64::NAN),
            "inf" | "+inf" | "infinity" => Ok(f64::INFINITY),
            "-inf" | "-infinity" => Ok(f64::NEG_INFINITY),
            other => other
                .parse()
                .map_err(|_| EditorError::BadValue(format!("'{text}' isn't a number"))),
        },
        other => Err(EditorError::WrongType(format!(
            "float() argument must be a string or a real number, not '{other}'"
        ))),
    }
}

/// A coordinate for the curve fill: a float; NaN crosses as null and an infinite one as
/// "inf" / "-inf" (`curve_json`'s rule), so a curve keeps the coordinate it was given.
fn fill_number(value: f64) -> Value {
    if value.is_infinite() {
        return json!(if value > 0.0 { "inf" } else { "-inf" });
    }
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// `_sens_data(adv)`: a new private curve and deadzone holding an Advanced curve of the
/// rules; a curve that cannot be fitted is kept as given.
pub(crate) fn curve_of_adv(adv: &Value) -> Result<(Curve, [f64; 4]), EditorError> {
    let name = adv
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| EditorError::NotFound("'kind'".into()))?;
    let kind = match name {
        "PiecewiseLinear" => Kind::PiecewiseLinear,
        "CubicSpline" => Kind::CubicSpline,
        "CubicBezierSpline" => Kind::CubicBezierSpline,
        other => return Err(EditorError::NotFound(format!("'{other}'"))),
    };
    let mut points: Vec<(f64, f64)> = Vec::new();
    for point in adv
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| EditorError::NotFound("'points'".into()))?
    {
        let pair = point
            .as_array()
            .filter(|p| p.len() == 2)
            .ok_or_else(|| EditorError::BadValue("a curve point is not an [x, y] pair".into()))?;
        points.push((float_of(&pair[0])?, float_of(&pair[1])?));
    }
    let as_point = |(x, y): (f64, f64)| Value::Array(vec![fill_number(x), fill_number(y)]);
    let symmetric = adv
        .get("symmetric")
        .is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)));
    let mut state = Map::new();
    state.insert("kind".into(), json!(kind.name()));
    state.insert("symmetric".into(), json!(symmetric));
    if kind == Kind::CubicBezierSpline {
        // Flat list: handle, knot, handle (the first knot has no left handle, the last none
        // on the right).
        let count = points.len().div_ceil(3);
        let mut knots = Vec::new();
        let mut at = 0;
        for i in 0..count {
            let mut take = |wanted: bool| {
                let point = wanted.then(|| points.get(at).copied()).flatten();
                if point.is_some() {
                    at += 1;
                }
                point.map_or(Value::Null, as_point)
            };
            let left = take(i > 0);
            let center = take(true);
            let right = take(i < count - 1);
            knots.push(Value::Array(vec![center, left, right]));
        }
        state.insert("knots".into(), Value::Array(knots));
    } else {
        state.insert(
            "points".into(),
            Value::Array(points.iter().map(|p| as_point(*p)).collect()),
        );
    }
    let mut filled = fill(kind, &Value::Object(state.clone()));
    if filled.error.is_some() {
        state.insert("fits".into(), json!(false));
        filled = fill(kind, &Value::Object(state));
    }
    let zone = adv
        .get("deadzone")
        .and_then(Value::as_array)
        .ok_or_else(|| EditorError::NotFound("'deadzone'".into()))?;
    let mut deadzone = [0.0; 4];
    for (slot, value) in deadzone.iter_mut().zip(zone) {
        *slot = float_of(value)?;
    }
    Ok((filled.curve, deadzone))
}

impl SensitivityRust {
    /// `c_read`: the axis read back (05 S157); remembers the axis and its device for the
    /// feed.
    pub(super) fn read(&self, handle: u64, key: &str) -> Result<Value, EditorError> {
        let parsed = parse_parent(key);
        let item = self.item(handle, key)?;
        let (Some((_, axis_id)), Some(item)) = (parsed, item.clone()) else {
            return Ok(json!({"parsed": parsed.is_some(), "item": item.is_some()}));
        };
        let device = normalize_uuid(&self.device_guid(handle));
        self.record(handle, |rec| {
            rec.axis_id = axis_id;
            rec.device = Some(device.clone());
        });
        let device_name = self
            .page(handle)
            .map(|page| page.device_name())
            .unwrap_or_default();
        let input = self.input_key(handle, key)?;
        let found = self.analyse(input.as_ref())?;
        if let Some(button) = &found.button {
            self.record(handle, |rec| {
                rec.buttons.insert(button.ident(), button.clone());
            });
        }
        let button = found
            .button
            .as_ref()
            .map(|button| json!({"ident": button.ident(), "name": button.name(&*self.world)}));
        Ok(json!({
            "parsed": true,
            "item": true,
            "axis_id": axis_id,
            "device": device,
            "title": format!("Sensitivity \u{2014} {device_name} \u{b7} {}", item.choice_label),
            "has": found.has,
            "normal": found.normal,
            "precision": found.precision,
            "button": button,
            "works": found.works,
            "left_out": found.left_out,
        }))
    }

    /// The window's pieces on one input of the open profile.
    fn analyse(&self, input: Option<&InputKey>) -> Result<Analysis, EditorError> {
        let Some(key) = input else {
            return Ok(Analysis::empty());
        };
        let facts = self.world.facts();
        let input_name =
            |guid: &str, kind: InputType, id: i64| self.world.input_name(guid, kind, id);
        self.with_profile(|model| -> Result<Analysis, EditorError> {
            let view = SummaryView::of(model.document());
            let mut out = Analysis::empty();
            let ours = find_ours(
                &view,
                model,
                key,
                facts.as_deref().map(|f| f as &dyn UsageFacts),
                &input_name,
            );
            if let Some(found) = &ours.1 {
                out.has = true;
                out.normal = Some(read_curve(found.normal)?);
                if let Some(precision) = found.precision {
                    out.precision = Some(read_curve(precision)?);
                    out.button = found.condition.and_then(Button::from_condition);
                    if found
                        .condition_input
                        .as_ref()
                        .is_some_and(|tested| tested.test == "switched")
                    {
                        out.works = "switched";
                    }
                }
            }
            out.left_out = left_out_names(&view, model, key, &ours);
            Ok(out)
        })
        .unwrap_or_else(|| Ok(Analysis::empty()))
    }

    /// The device's axis list (05 S155, the window opened for a whole device): every axis of
    /// the page in its order, each with its key, its shown name and whether it has the
    /// window's pieces (`has`: the dot). Reads only; the feed's axis is unchanged.
    pub(super) fn axes(&self, handle: u64) -> Result<Value, EditorError> {
        let mut rows = Vec::new();
        for item in self.ordered_items(handle)? {
            if item.kind != InputType::JoystickAxis {
                continue;
            }
            let key = item.key();
            let input = self.input_key(handle, &key)?;
            let has = self.analyse(input.as_ref())?.has;
            rows.push(json!({"key": key, "name": item.choice_label, "has": has}));
        }
        Ok(Value::Array(rows))
    }
}
