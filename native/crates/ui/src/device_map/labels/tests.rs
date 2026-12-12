// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/labels_golden.json` was made by running the real
//! `gremlin/ui/device_map_labels.py` (`testdata/gen_labels.py`) over fake profile objects built
//! from the same description this test reads.

use serde_json::Value;

use super::*;

const GOLDEN: &str = include_str!("../testdata/labels_golden.json");

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

fn action_of(spec: &Value) -> LabelAction {
    let s = |k: &str| spec.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    LabelAction {
        tag: s("tag"),
        description: s("description"),
        keys: strings(spec.get("keys")),
        dest_label: s("dest_label"),
        change_type: s("change_type"),
        target_modes: strings(spec.get("target_modes")),
        text: s("text"),
    }
}

fn profile_of(spec: &Value) -> LabelProfile {
    let modes = spec.get("modes").and_then(Value::as_array).map(|a| {
        a.iter()
            .map(|m| ModeNode {
                value: m["value"].as_str().unwrap().to_owned(),
                parent: m["parent"].as_str().unwrap().to_owned(),
            })
            .collect()
    });
    let mut inputs: HashMap<String, Vec<LabelItem>> = HashMap::new();
    for (guid, items) in spec["inputs"].as_object().unwrap() {
        let key = guid_key(guid).unwrap();
        let rows = items
            .as_array()
            .unwrap()
            .iter()
            .map(|i| LabelItem {
                mode: i["mode"].as_str().unwrap().to_owned(),
                kind: match i["kind"].as_str().unwrap() {
                    "btn" => Some(Kind::Button),
                    "axis" => Some(Kind::Axis),
                    "hat" => Some(Kind::Hat),
                    _ => None,
                },
                input_id: i["input_id"].as_i64(),
                sequences: i["sequences"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|seq| seq.as_array().map(|a| a.iter().map(action_of).collect()))
                    .collect(),
            })
            .collect();
        inputs.insert(key, rows);
    }
    LabelProfile { modes, inputs }
}

#[test]
fn labels_match_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let profiles: HashMap<String, LabelProfile> = golden["profiles"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, spec)| (name.clone(), profile_of(spec)))
        .collect();
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() > 100);
    for (n, case) in cases.iter().enumerate() {
        let profile = case["profile"].as_str().map(|p| &profiles[p]);
        let got = action_labels(
            profile,
            case["guid"].as_str().unwrap(),
            case["mode"].as_str().unwrap(),
            case["prefer"].as_bool().unwrap(),
            case["join"].as_bool().unwrap(),
        );
        let want: Vec<(String, String)> = case["labels"]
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
        assert_eq!(got, want, "case {n}: {case}");
    }
}

#[test]
fn mode_order_and_texts_match_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for (name, want) in golden["orders"].as_object().unwrap() {
        let got = match golden["profiles"].get(name) {
            Some(spec) => mode_order(&profile_of(spec)),
            None => mode_order(&LabelProfile::default()),
        };
        assert_eq!(got, strings(Some(want)), "mode order of {name}");
    }
    for t in golden["texts"].as_array().unwrap() {
        assert_eq!(
            action_text(&action_of(&t["action"])),
            t["text"].as_str().unwrap(),
            "{t}"
        );
    }
}
