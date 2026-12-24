// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the base editor rules over a fake action, step by step, against the saved answers
//! in `testdata/base_golden.json` (trimmed of the append, drop and remove steps and of the
//! `inputItemChanged` notice, which 16 S129 and L14 remove).

use super::*;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/base_golden.json");

fn state(b: &ActionBase) -> Value {
    serde_json::json!({
        "actionLabel": b.label(),
        "activateOnPress": b.activate_on_press(),
        "activateOnRelease": b.activate_on_release(),
        "mode": b.activation().name(),
        "canChangeActivation": b.can_change_activation(),
    })
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn matches_the_saved_base_answers_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let mut b = ActionBase::new(
            Activation::from_name(sc["mode"].as_str().unwrap()).unwrap(),
            sc["action_label"].as_str().unwrap().to_owned(),
        );
        assert_eq!(state(&b), sc["state0"], "{label}: start");
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let mut ret = Value::Null;
            let (effects, error) = match step[0].as_str().unwrap() {
                "press" => {
                    let o = b.set_activate_on_press(step[1].as_bool().unwrap());
                    (o.effects, o.result.err())
                }
                "release" => {
                    let o = b.set_activate_on_release(step[1].as_bool().unwrap());
                    (o.effects, o.result.err())
                }
                "label" => {
                    let o = b.set_action_label(step[1].as_str().unwrap());
                    (o.effects, o.result.err())
                }
                "behavior" => {
                    let o = b.behavior_changed();
                    (o.effects, o.result.err())
                }
                "compat" => {
                    let list: Value = serde_json::from_str(step[1].as_str().unwrap()).unwrap();
                    let avail: Vec<(String, String)> = step[2]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| {
                            (
                                p[0].as_str().unwrap().to_owned(),
                                p[1].as_str().unwrap().to_owned(),
                            )
                        })
                        .collect();
                    match compatible_actions(&list, &avail) {
                        Ok(names) => {
                            ret = serde_json::json!(names);
                            (Vec::new(), None)
                        }
                        Err(e) => (Vec::new(), Some(e)),
                    }
                }
                other => panic!("unknown op {other}"),
            };
            let effects: Vec<String> = effects.iter().map(Effect::text).collect();
            assert_eq!(effects, texts(&want["effects"]), "effects: {ctx}");
            let error = error.map(|e| e.to_string());
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            assert_eq!(ret, want["ret"], "return: {ctx}");
            assert_eq!(state(&b), want["state"], "state: {ctx}");
            steps += 1;
        }
    }
    assert!(steps > 200, "{steps} steps");
}

#[test]
fn shared_with_names_every_input() {
    assert_eq!(shared_with_text(&[]), "");
    assert_eq!(
        shared_with_text(&["A".to_owned(), "B".to_owned()]),
        "Shared with A, B. OK changes it for every input that uses it."
    );
    assert_eq!(
        input_name(None, "Button 3", "Default"),
        "Unknown device Button 3 (Default)"
    );
}

/// A kind that fits is offered by name, in the person's order; the rule has no special kind left
/// (the Root kind is gone, 16 S131).
#[test]
fn a_kind_called_root_is_not_special() {
    let all = vec![("Root".to_owned(), "root".to_owned())];
    let names = compatible_actions(&serde_json::json!([]), &all).unwrap();
    assert_eq!(names, vec!["Root".to_owned()]);
}
