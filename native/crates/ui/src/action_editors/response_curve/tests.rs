// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the real Python `ResponseCurveModel` over fakes
//! (`testdata/gen_response_curve.py`) against these rules, step by step: the effects in
//! order, the exception, the return value and the state, every float as Python's repr.

use super::*;
use crate::action_editors::curve::{Curve, Kind};
use gremlin_core::profile_xml::py_float;
use serde_json::Value;
use sha2::{Digest, Sha256};

const GOLDEN: &str = include_str!("../testdata/response_curve_golden.json");

fn num(v: &Value) -> f64 {
    v.as_str().expect("float as text").parse().expect("float")
}

fn kind_of(code: &str) -> Kind {
    match code {
        "PL" => Kind::PiecewiseLinear,
        "CS" => Kind::CubicSpline,
        _ => Kind::CubicBezierSpline,
    }
}

fn coords(v: &Value) -> Vec<(f64, f64)> {
    v.as_array()
        .expect("points")
        .iter()
        .map(|p| (p[0].as_f64().expect("x"), p[1].as_f64().expect("y")))
        .collect()
}

fn build(code: &str, points: &[(f64, f64)], symmetric: bool) -> Curve {
    let kind = kind_of(code);
    let mut curve = if points.is_empty() {
        // `Curve()` with no points: the class's own default points.
        match kind {
            Kind::CubicBezierSpline => Curve::new(
                kind,
                &[(-1.0, -1.0), (-0.95, -0.95), (0.95, 0.95), (1.0, 1.0)],
            ),
            _ => Curve::new(kind, &[(-1.0, -1.0), (1.0, 1.0)]),
        }
    } else {
        Curve::new(kind, points)
    }
    .expect("curve");
    curve.set_symmetric(symmetric).expect("symmetric");
    curve
}

fn view_text(v: &PointView) -> String {
    let q = |p: Option<(f64, f64)>| {
        p.map_or("None".to_owned(), |p| {
            format!("({},{})", py_float(p.0), py_float(p.1))
        })
    };
    format!("{} L{} R{}", q(Some(v.center)), q(v.left), q(v.right))
}

fn state(e: &ResponseCurveEditor) -> Value {
    let mut out = serde_json::Map::new();
    out.insert("curveType".into(), e.curve_type().into());
    out.insert("isSymmetric".into(), e.is_symmetric().into());
    out.insert("selectedPoint".into(), e.selected_point().into());
    out.insert("curve".into(), dump_curve(e.curve()).into());
    let dz: Vec<Value> = e
        .deadzone_values()
        .iter()
        .map(|v| py_float(*v).into())
        .collect();
    out.insert("deadzone".into(), dz.into());
    out.insert("liveValue".into(), py_float(e.live_value()).into());
    out.insert("liveInUse".into(), e.live_in_use().into());
    out.insert("curveColor".into(), e.curve_color().into());
    out.insert("extraCurves".into(), e.extra_curves().to_string().into());
    out.insert("showUnchanged".into(), e.show_unchanged().into());
    let coord = match e.selected_point_coord() {
        Ok(c) => format!("({},{})", py_float(c.0), py_float(c.1)),
        Err(err) => format!("!{}: {}", err.class, err.text),
    };
    out.insert("selectedPointCoord".into(), coord.into());
    let live = match e.live_output() {
        Ok(v) => py_float(v),
        Err(err) => format!("!{}: {}", err.class, err.text),
    };
    out.insert("liveOutput".into(), live.into());
    let line = match e.line_points() {
        Ok(points) => {
            let text: Vec<String> = points
                .iter()
                .map(|p| format!("{},{}", py_float(p.0), py_float(p.1)))
                .collect();
            let digest = Sha256::digest(text.join(";").as_bytes());
            digest.iter().map(|b| format!("{b:02x}")).collect()
        }
        Err(err) => format!("!{}: {}", err.class, err.text),
    };
    out.insert("linePoints".into(), line.into());
    Value::Object(out)
}

/// Runs one step; returns (effects, error, return value).
fn step(e: &mut ResponseCurveEditor, s: &[Value]) -> (Vec<Effect>, Option<SlotError>, Value) {
    let name = s[0].as_str().expect("op");
    let i = |n: usize| s[n].as_i64().expect("int");
    let b = |n: usize| s[n].as_bool().expect("bool");
    let text = |n: usize| s[n].as_str().expect("text");
    macro_rules! done {
        ($o:expr) => {{
            let o = $o;
            (o.effects, o.result.err(), Value::Null)
        }};
    }
    match name {
        "add" => done!(e.add_control_point(num(&s[1]), num(&s[2]))),
        "remove" => done!(e.remove_control_point(i(1))),
        "setpoint" => done!(e.set_control_point(num(&s[1]), num(&s[2]), i(3), b(4))),
        "sethandle" => done!(e.set_control_handle(num(&s[1]), num(&s[2]), i(3), text(4), b(5))),
        "updsel" => done!(e.update_selected_point(num(&s[1]), num(&s[2]))),
        "widget" => done!(e.set_widget_size(i(1))),
        "invert" => done!(e.invert_curve()),
        "reset" => done!(e.reset_to_default()),
        "missed" => done!(e.trace_missed_press(num(&s[1]), num(&s[2]))),
        "beginscale" => {
            let o = e.begin_scale(i(1), text(2));
            let ret = match &o.result {
                Ok(v) => Value::Bool(*v),
                Err(_) => Value::Null,
            };
            (o.effects, o.result.err(), ret)
        }
        "scaleto" => done!(e.scale_to(num(&s[1]))),
        "redraw" => done!(e.redraw_elements()),
        "setsym" => done!(e.set_symmetric(b(1))),
        "settype" => done!(e.set_curve_type(text(1))),
        "setsel" => done!(e.set_selected_point(i(1))),
        "setlive" => done!(e.set_live(num(&s[1]))),
        "setinuse" => done!(e.set_live_in_use(b(1))),
        "setcolor" => done!(e.set_curve_color(text(1))),
        "setextra" => {
            let v: Value = serde_json::from_str(text(1)).expect("json");
            done!(e.set_extra_curves(v))
        }
        "setunchanged" => done!(e.set_show_unchanged(b(1))),
        "dzread" => {
            e.deadzone_object();
            (Vec::new(), None, Value::Null)
        }
        "dzset" => done!(e.deadzone_set(i(1) as usize, num(&s[2]))),
        "readpoints" => {
            let o = e.control_points();
            let ret = match &o.result {
                Ok(p) => serde_json::json!({
                    "views": p.views.iter().map(view_text).collect::<Vec<_>>(),
                    "reset": p.reset,
                    "created": p.created,
                }),
                Err(_) => Value::Null,
            };
            (o.effects, o.result.err(), ret)
        }
        "kept" => {
            let kept = e.kept_curves();
            let ret: serde_json::Map<String, Value> = kept
                .iter()
                .map(|(k, c)| ((*k).to_owned(), dump_curve(c).into()))
                .collect();
            let back = kept.into_iter().map(|(k, c)| (k.to_owned(), c)).collect();
            e.restore_kept(back).expect("restore");
            (Vec::new(), None, Value::Object(ret))
        }
        "replace" => {
            let curve = Curve::new(
                kind_of(text(1)),
                &coords(&serde_json::from_str(text(2)).unwrap()),
            )
            .expect("curve");
            e.replace_curve(curve);
            (Vec::new(), None, Value::Null)
        }
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let curve = build(
            sc["kind"].as_str().unwrap(),
            &coords(&sc["points"]),
            sc["symmetric"].as_bool().unwrap(),
        );
        let dz: Vec<f64> = sc["deadzone"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let mut editor = ResponseCurveEditor::new(
            curve,
            [dz[0], dz[1], dz[2], dz[3]],
            sc["detached"].as_bool().unwrap(),
        );
        editor.trace_on = sc["trace"].as_bool().unwrap();
        let script = sc["steps"].as_array().unwrap();
        let results = sc["results"].as_array().unwrap();
        for (n, (s, want)) in script.iter().zip(results).enumerate() {
            let s = s.as_array().unwrap();
            let (effects, error, ret) = step(&mut editor, s);
            let effects: Vec<String> = effects.iter().map(Effect::text).collect();
            let want_effects: Vec<String> = want["effects"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            let ctx = format!("{label} step {n} {s:?}");
            assert_eq!(effects, want_effects, "effects: {ctx}");
            let error = error.map(|e| format!("{}: {}", e.class, e.text));
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            assert_eq!(ret, want["ret"], "return: {ctx}");
            assert_eq!(state(&editor), want["state"], "state: {ctx}");
            steps += 1;
        }
    }
    assert!(steps > 500, "{steps} steps");
}
