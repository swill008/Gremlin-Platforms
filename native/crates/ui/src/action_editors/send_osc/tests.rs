// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Send OSC editor over real action data and a fake target list, step by
//! step, against the saved answers in `testdata/send_osc_golden.json`.

use super::*;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/send_osc_golden.json");

fn rows(v: &Value) -> Vec<ValueRow> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| ValueRow {
            source: r["source"].as_str().unwrap().to_owned(),
            value: r["value"].as_str().unwrap().to_owned(),
            kind: r["type"].as_str().unwrap().to_owned(),
        })
        .collect()
}

fn targets(v: &Value) -> Vec<Target> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|t| Target {
            id: t["id"].as_str().unwrap().to_owned(),
            name: t["name"].as_str().unwrap().to_owned(),
            host: t["host"].as_str().unwrap().to_owned(),
            port: t["port"].to_string(),
        })
        .collect()
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let list = targets(&sc["targets"]);
        let i = &sc["initial"];
        let mut e = SendOscEditor::new(
            i["target"].as_str().unwrap().to_owned(),
            i["target_name"].as_str().unwrap().to_owned(),
            i["address"].as_str().unwrap().to_owned(),
            rows(&i["values"]),
            i["inputMin"].as_str().unwrap().parse().unwrap(),
            i["inputMax"].as_str().unwrap().parse().unwrap(),
        );
        assert_eq!(e.state(), sc["state0"], "{label}: start");
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let text = |k: usize| step[k].as_str().unwrap();
            let num = |k: usize| step[k].as_str().unwrap().parse::<f64>().unwrap();
            let mut ret = Value::Null;
            let o = match text(0) {
                "target" => e.set_target(text(1), &list),
                "address" => e.set_address(text(1)),
                "min" => e.set_input_min(num(1)),
                "max" => e.set_input_max(num(1)),
                "add" => e.add_value(),
                "remove" => e.remove_value(step[1].as_i64().unwrap()),
                "field" => e.set_value_field(step[1].as_i64().unwrap(), text(2), text(3)),
                "choices" => {
                    let r = e.target_choices(&list);
                    ret = Value::Array(r.result.unwrap());
                    Outcome {
                        effects: r.effects,
                        result: Ok(()),
                    }
                }
                "changed" => e.targets_changed(&list),
                other => panic!("unknown op {other}"),
            };
            let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
            let want_effects: Vec<String> = want["effects"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(effects, want_effects, "effects: {ctx}");
            assert_eq!(ret, want["ret"], "return: {ctx}");
            assert_eq!(e.state(), want["state"], "state: {ctx}");
            steps += 1;
        }
    }
    assert!(steps > 200, "{steps} steps");
}
