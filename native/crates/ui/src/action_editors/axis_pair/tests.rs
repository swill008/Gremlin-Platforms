// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Merge Axis editor's axis properties and `switch_instance`, step by step,
//! against the saved answers in `testdata/axis_pair_golden.json`.

use super::*;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/axis_pair_golden.json");

fn ident(v: &Value) -> AxisId {
    AxisId {
        device_guid: v[0].as_str().map(str::to_owned),
        input_type: v[1].as_str().map(str::to_owned),
        input_id: v[2].as_i64(),
    }
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn state(e: &AxisPairEditor) -> Value {
    let t = |a: &AxisId| serde_json::json!([a.device_guid, a.input_type, a.input_id]);
    serde_json::json!({
        "axis1": t(e.axis(1)), "axis2": t(e.axis(2)),
        "view1": t(e.view(1)), "view2": t(e.view(2)),
    })
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let mut e = AxisPairEditor::new([ident(&sc["axis1"]), ident(&sc["axis2"])]);
        let here = ident(&sc["here"]);
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let o = match step[0].as_str().unwrap() {
                "show" => {
                    let o = e.show(step[1].as_u64().unwrap() as usize);
                    Outcome {
                        effects: o.effects,
                        result: Ok(()),
                    }
                }
                "set" => e.set_axis(step[1].as_u64().unwrap() as usize, ident(&step[2])),
                "switch" => e.switch_instance(
                    step[1].as_str().unwrap(),
                    step[2].as_bool().unwrap(),
                    step[3].as_bool().unwrap(),
                    &here,
                    0,
                ),
                other => panic!("unknown op {other}"),
            };
            let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
            assert_eq!(effects, texts(&want["effects"]), "effects: {ctx}");
            assert_eq!(state(&e), want["state"], "state: {ctx}");
            steps += 1;
        }
    }
    assert!(steps > 100, "{steps} steps");
}
