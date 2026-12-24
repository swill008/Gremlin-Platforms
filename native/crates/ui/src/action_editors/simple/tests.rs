// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the table-driven editors over real action data and a fake binding, step by
//! step, against the saved answers in `testdata/simple_golden.json` (trimmed of the Chain and
//! Root scenarios and of the `inputItemChanged` notice, which 16 S23, S131 and L14 remove; the
//! new Chain and Wait rules have their own tests below).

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
    } else {
        Val::L(strings(&o["l"]))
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
            // Hat Buttons' count comes from fields.
            let got = have.get(name).or_else(|| {
                let field = spec.props.iter().find(|p| p.qml == name).map(|p| p.field);
                field.and_then(|f| have.get(f))
            });
            let got = match (got, name.as_str()) {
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
fn matches_the_saved_answers_step_by_step() {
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
            let error = error.map(|x| x.to_string());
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

fn editor(name: &str, data: &[(&str, Val)]) -> SimpleEditor {
    let spec = spec_of(name).expect("spec");
    let data: BTreeMap<String, Val> = data
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    SimpleEditor::new(spec, data)
}

/// 16 S23, S29: a Chain's steps are one setting: 0 is refused with its words and is not written,
/// 3 is written and tells QML.
#[test]
fn a_chains_steps_are_a_setting_with_a_minimum_of_one() {
    let mut e = editor("chain", &[("steps", Val::I(2)), ("timeout", Val::F(1.0))]);
    assert_eq!(e.get("steps"), Some(Val::I(2)));
    let refused = e.set("steps", Val::I(0));
    assert_eq!(
        refused
            .result
            .err()
            .map(|x| x.detail().to_owned())
            .as_deref(),
        Some("A Chain has at least 1 step.")
    );
    assert_eq!(
        e.get("steps"),
        Some(Val::I(2)),
        "a refused value is not written"
    );
    let ok = e.set("steps", Val::I(3));
    assert!(ok.result.is_ok());
    let effects: Vec<String> = ok.effects.iter().map(Effect::text).collect();
    assert!(effects.iter().any(|t| t == "sig:changed"), "{effects:?}");
    assert_eq!(e.get("steps"), Some(Val::I(3)));
    assert!(e.get("chainCount").is_none(), "the list count is gone");
    assert!(e.call("addSequence", &[]).result.is_err());
}

/// 06 S65, 16 S29: Wait's three settings, its 10 ms minimum and its repeat words.
#[test]
fn the_wait_editor_reads_and_writes_its_three_settings() {
    let mut e = editor(
        "wait",
        &[
            ("wait_ms", Val::I(200)),
            ("repeat_mode", Val::S("hold".into())),
            ("repeat_count", Val::I(2)),
        ],
    );
    assert_eq!(e.get("waitMs"), Some(Val::I(200)));
    assert_eq!(e.get("repeatMode"), Some(Val::S("hold".into())));
    assert_eq!(e.get("repeatCount"), Some(Val::I(2)));
    assert!(
        e.set("waitMs", Val::I(9)).result.is_err(),
        "9 ms is refused"
    );
    assert_eq!(e.get("waitMs"), Some(Val::I(200)));
    assert!(e.set("waitMs", Val::I(10)).result.is_ok());
    assert_eq!(e.get("waitMs"), Some(Val::I(10)));
    let bad = e.set("repeatMode", Val::S("forever".into()));
    assert_eq!(
        bad.result.err().map(|x| x.detail().to_owned()).as_deref(),
        Some("Received invalid repeat mode forever")
    );
    assert!(e.set("repeatMode", Val::S("toggle".into())).result.is_ok());
    assert!(e.set("repeatCount", Val::I(0)).result.is_err());
    assert!(e.set("repeatCount", Val::I(5)).result.is_ok());
    assert_eq!(e.get("repeatCount"), Some(Val::I(5)));
}
