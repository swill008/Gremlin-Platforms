// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Map to Keyboard editor against the saved answers in
//! `testdata/map_to_keyboard_golden.json`.

use super::*;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/map_to_keyboard_golden.json");

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let names = |v: &Value| -> Vec<String> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_owned())
                .collect()
        };
        let mut e = MapToKeyboardEditor::new(names(&sc["initial"]));
        let table = sc["table"].as_object().unwrap();
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let recorded: Vec<ResolvedKey> = step
                .as_array()
                .unwrap()
                .iter()
                .map(|code| {
                    let key = &table[code.as_str().unwrap()];
                    ResolvedKey {
                        name: key[0].as_str().unwrap().to_owned(),
                        modifier: key[1].as_bool().unwrap(),
                    }
                })
                .collect();
            let o = e.update_inputs(&recorded);
            let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
            assert_eq!(effects, names(&want["effects"]), "{label} step {n}");
            assert_eq!(e.key_combination(), want["keyCombination"], "{label} {n}");
            assert_eq!(e.keys(), names(&want["keys"]), "{label} step {n}");
            steps += 1;
        }
    }
    assert!(steps > 50, "{steps} steps");
}
