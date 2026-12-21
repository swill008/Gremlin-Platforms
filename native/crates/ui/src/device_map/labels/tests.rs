// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/labels_golden.json` was made by running the real
//! `gremlin/ui/device_map_labels.py` (saved answers, kept by hand) over fake profile objects built
//! from the same description this test reads.

use serde_json::Value;

use super::*;

const GOLDEN: &str = include_str!("../testdata/labels_golden.json");

fn profile_of(spec: &Value) -> LabelProfile {
    profile_from_json(spec).unwrap()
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
        assert_eq!(got, strings_of(Some(want)), "mode order of {name}");
    }
    for t in golden["texts"].as_array().unwrap() {
        assert_eq!(
            action_text(&action_of(&t["action"])),
            t["text"].as_str().unwrap(),
            "{t}"
        );
    }
}
