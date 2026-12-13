// SPDX-License-Identifier: GPL-3.0-only

//! A Response Curve's state as JSON, as `rc_state` and `rc_write` of the editors' backend
//! carry it (`action_plugins/response_curve/model.py` `_curve_state`, `_fill`): numbers keep
//! being ints or floats, a NaN coordinate crosses as `null` and an infinite one as `"inf"` / `"-inf"`. Qt-free; the editor model
//! (`action_editor_models.rs`) and the backend's detached record share it.

use serde_json::{json, Map, Value};

use super::curve::{Curve, Kind, Knot, P};
use super::Num;

pub fn rc_num(v: &Value) -> Num {
    // An infinite coordinate crosses as the text "inf" / "-inf" (a JSON number cannot hold
    // it; the Sensitivity window's Advanced curves may carry one, as Python's did).
    match v.as_str() {
        Some("inf") => return Num::f(f64::INFINITY),
        Some("-inf") => return Num::f(f64::NEG_INFINITY),
        _ => {}
    }
    match v.as_i64() {
        Some(i) if !v.is_f64() => Num {
            v: i as f64,
            int: true,
        },
        _ => Num::f(v.as_f64().unwrap_or(f64::NAN)),
    }
}

pub fn rc_point(v: &Value) -> Option<P> {
    Some(P {
        x: rc_num(v.get(0)?),
        y: rc_num(v.get(1)?),
    })
}

/// A curve as `rc_state` sends it: `{"kind", "symmetric", "points" | "knots"}`.
pub fn rc_curve_of(v: &Value) -> Option<Curve> {
    let kind = Kind::from_name(v.get("kind")?.as_str()?)?;
    let symmetric = v.get("symmetric")?.as_bool()?;
    let points = v
        .get("points")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(rc_point).collect())
        .unwrap_or_default();
    let knots = v
        .get("knots")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|k| {
                    Some(Knot {
                        center: rc_point(k.get(0)?)?,
                        left: k.get(1).and_then(rc_point),
                        right: k.get(2).and_then(rc_point),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // A Bezier curve's lookup as the Python object holds it (a failed fit left the old one).
    let lookup: Option<Vec<Vec<(f64, f64)>>> =
        v.get("lookup").and_then(Value::as_array).map(|segs| {
            segs.iter()
                .map(|seg| {
                    seg.as_array()
                        .map(|pts| {
                            pts.iter()
                                .map(|p| (rc_num(&p[0]).v, rc_num(&p[1]).v))
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect()
        });
    Some(match (kind, lookup) {
        (Kind::CubicBezierSpline, Some(lookup)) => {
            Curve::from_parts_with_lookup(kind, symmetric, knots, lookup)
        }
        _ => Curve::from_parts(kind, symmetric, points, knots),
    })
}

pub fn rc_num_json(n: Num) -> Value {
    if n.int {
        json!(n.v as i64)
    } else {
        serde_json::Number::from_f64(n.v).map_or(Value::Null, Value::Number)
    }
}

pub fn rc_point_json(p: &P) -> Value {
    json!([rc_num_json(p.x), rc_num_json(p.y)])
}

/// A curve as `rc_write` takes it; `fits`: Python's lookup can be built from the points
/// (when not, the data keeps its old lookup, as after Python's failed `fit`).
pub fn rc_curve_json(curve: &Curve) -> Value {
    let mut out = Map::new();
    out.insert("kind".into(), json!(curve.kind.name()));
    out.insert("symmetric".into(), json!(curve.is_symmetric()));
    match curve.kind {
        Kind::CubicBezierSpline => {
            let knots: Vec<Value> = curve
                .knots
                .iter()
                .map(|k| {
                    json!([
                        rc_point_json(&k.center),
                        k.left.as_ref().map_or(Value::Null, rc_point_json),
                        k.right.as_ref().map_or(Value::Null, rc_point_json),
                    ])
                })
                .collect();
            out.insert("knots".into(), Value::Array(knots));
            out.insert("fits".into(), json!(curve.fits()));
        }
        _ => {
            let points: Vec<Value> = curve.points.iter().map(rc_point_json).collect();
            out.insert("points".into(), Value::Array(points));
        }
    }
    Value::Object(out)
}

pub fn rc_deadzone_of(v: &Value) -> [f64; 4] {
    let mut out = [0.0; 4];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = v.get(i).map_or(0.0, |n| rc_num(n).v);
    }
    out
}
