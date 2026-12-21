// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the table-driven editors over real action data and a fake binding, step by
//! step, against the saved answers in `testdata/simple_golden.json`.

use super::*;
use gremlin_core::py_repr::float_repr;
use serde_json::Value;
use sha2::{Digest, Sha256};

const GOLDEN: &str = include_str!("../testdata/simple_golden.json");

fn val(v: &Value) -> Val {
    let o = v.as_object().expect("typed value");
    if let Some(f) = o.get("f") {
        Val::F(f.as_str().expect("f").parse().expect("float"))
    } else if let Some(i) = o.get("i") {
        Val::I(i.as_i64().expect("i"))
    } else if let Some(s) = o.get("s") {
        Val::S(s.as_str().expect("s").to_owned())
    } else if let Some(b) = o.get("b") {
        Val::B(b.as_bool().expect("b"))
    } else if let Some(l) = o.get("l") {
        Val::L(strings(l))
    } else {
        Val::LL(
            o["ll"]
                .as_array()
                .expect("ll")
                .iter()
                .map(strings)
                .collect(),
        )
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|s| s.as_str().expect("text").to_owned())
        .collect()
}

fn texts(v: &Value) -> Vec<String> {
    strings(v)
}

fn state(e: &SimpleEditor, spec: &ModelSpec) -> Value {
    let mut props = serde_json::Map::new();
    for p in spec.props {
        if let Some(v) = e.get(p.qml) {
            props.insert(p.qml.to_owned(), v.text().into());
        }
    }
    let mut fields = serde_json::Map::new();
    for (k, v) in e.data() {
        fields.insert(k.clone(), v.text().into());
    }
    serde_json::json!({"props": props, "fields": fields})
}

/// The properties and fields the golden lists, as the Rust editor shows them.
fn compare_state(e: &SimpleEditor, spec: &ModelSpec, want: &Value, ctx: &str) {
    let have = state(e, spec);
    for key in ["props", "fields"] {
        let want = want[key].as_object().expect("state map");
        let have = have[key].as_object().expect("state map");
        for (name, want_text) in want {
            // Chain's count and Hat Buttons' count come from fields.
            let got = have.get(name).or_else(|| {
                let field = spec.props.iter().find(|p| p.qml == name).map(|p| p.field);
                field.and_then(|f| have.get(f))
            });
            let got = match (got, name.as_str()) {
                (_, "chainCount") => {
                    let n = e.get("chainCount").map_or("?".to_owned(), |v| v.text());
                    Some(Value::from(n))
                }
                (_, "graphValues") => {
                    let text: Vec<String> =
                        e.graph_values().iter().map(|v| float_repr(*v)).collect();
                    let digest = Sha256::digest(text.join(";").as_bytes());
                    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
                    Some(Value::from(format!("'{hex}'")))
                }
                (_, "buttonCount") => e.data().get("button_count").map(|v| Value::from(v.text())),
                (g, _) => g.cloned(),
            };
            assert_eq!(got.as_ref(), Some(want_text), "{key} {name}: {ctx}");
        }
    }
}

#[test]
fn matches_the_python_models_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let spec = spec_of(sc["model"].as_str().unwrap()).expect("spec");
        let data: BTreeMap<String, Val> = sc["initial"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), val(v)))
            .collect();
        let mut e = SimpleEditor::new(spec, data);
        e.first_mode = sc["first_mode"].as_str().unwrap().to_owned();
        e.enumeration_index = sc["enumeration_index"].as_i64().unwrap();
        compare_state(&e, spec, &sc["state0"], label);
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let (effects, error, ret) = if step[0] == "set" {
                let o = e.set(step[1].as_str().unwrap(), val(&step[2]));
                (o.effects, o.result.err(), None)
            } else {
                let args: Vec<Val> = step[2].as_array().unwrap().iter().map(val).collect();
                let o = e.call(step[1].as_str().unwrap(), &args);
                let ret = o.result.clone().ok().flatten();
                (o.effects, o.result.err(), ret)
            };
            let effects: Vec<String> = effects.iter().map(Effect::text).collect();
            assert_eq!(effects, texts(&want["effects"]), "effects: {ctx}");
            let error = error.map(|x| format!("{}: {}", x.class, x.text));
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            let want_ret = if want["ret"].is_null() {
                None
            } else {
                Some(val(&want["ret"]))
            };
            assert_eq!(ret, want_ret, "return: {ctx}");
            compare_state(&e, spec, &want["state"], &ctx);
            steps += 1;
        }
    }
    assert!(steps > 300, "{steps} steps");
}

/// 05 S185, S186: Map to vJoy's Direction and Button moves the axis to take the stored names
/// or "" (Not set), tell QML through their own signals, and refuse any other name.
#[test]
fn map_to_vjoy_direction_and_button_end() {
    let spec = spec_of("map_to_vjoy").expect("spec");
    let data: BTreeMap<String, Val> = [
        ("vjoy_hat_direction".to_owned(), Val::S(String::new())),
        ("axis_button_end".to_owned(), Val::S(String::new())),
    ]
    .into_iter()
    .collect();
    let mut e = SimpleEditor::new(spec, data);
    for (qml, value, signal) in [
        (
            "vjoyHatDirection",
            "north-east",
            "sig:vjoyHatDirectionChanged",
        ),
        ("vjoyHatDirection", "", "sig:vjoyHatDirectionChanged"),
        ("axisButtonEnd", "upper", "sig:axisButtonEndChanged"),
        ("axisButtonEnd", "lower", "sig:axisButtonEndChanged"),
    ] {
        let o = e.set(qml, Val::S(value.to_owned()));
        assert!(o.result.is_ok(), "{qml} {value}");
        let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
        assert!(
            effects.iter().any(|t| t == signal),
            "{qml} {value}: {effects:?}"
        );
        assert_eq!(e.get(qml), Some(Val::S(value.to_owned())));
    }
    assert!(e
        .set("vjoyHatDirection", Val::S("center".to_owned()))
        .result
        .is_err());
    assert!(e
        .set("axisButtonEnd", Val::S("middle".to_owned()))
        .result
        .is_err());
    assert_eq!(e.get("axisButtonEnd"), Some(Val::S("lower".to_owned())));
}
