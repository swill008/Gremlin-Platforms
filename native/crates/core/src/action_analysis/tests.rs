// SPDX-License-Identifier: GPL-3.0-only

//! `testdata/expected.json` was written by `test/golden_files/make_action_analysis_expected.py`
//! from Python's `action_analysis.action_sequence_feedback` over a crafted profile (every
//! warning branch), the action tree's fake profile and `actions_all.xml`, each binding read as
//! an axis, a button and a hat. The same bindings are asked here over the Rust profile model.

use serde_json::Value;

use super::*;
use crate::profile_model::LoadContext;

const EXPECTED: &str = include_str!("testdata/expected.json");
const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");

fn load(text: &str) -> ProfileModel {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
}

/// What Python recorded for a behavior: `[[type, message], ...]` sorted by message.
fn rust_answer(model: &ProfileModel, root: &str, behavior: &str) -> Value {
    let mut found: Vec<(String, i64)> = sequence_feedback(model, root, behavior)
        .into_iter()
        .map(|f| (f.message, f.kind.value()))
        .collect();
    found.sort();
    Value::Array(
        found
            .into_iter()
            .map(|(m, k)| serde_json::json!([k, m]))
            .collect(),
    )
}

#[test]
fn every_binding_matches_python() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut asked = 0;
    let mut warned = 0;
    for profile in expected["profiles"].as_array().unwrap() {
        let name = profile["name"].as_str().unwrap();
        let model = match name {
            "actions_all" => load(ACTIONS_ALL),
            _ => load(profile["xml"].as_str().unwrap()),
        };
        for case in profile["cases"].as_array().unwrap() {
            let root = case["root"].as_str().unwrap();
            for (python, rust) in [
                ("JoystickAxis", "axis"),
                ("JoystickButton", "button"),
                ("JoystickHat", "hat"),
            ] {
                let want = &case["results"][python];
                assert_eq!(
                    &rust_answer(&model, root, rust),
                    want,
                    "{name} {root} {rust}"
                );
                asked += 1;
                warned += usize::from(!want.as_array().unwrap().is_empty());
            }
        }
    }
    // The crafted profile reaches all three messages; actions_all has none.
    assert!(asked >= 100, "{asked}");
    assert!(warned >= 15, "{warned}");
}

#[test]
fn only_an_axis_is_looked_at() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let crafted = &expected["profiles"][0];
    let model = load(crafted["xml"].as_str().unwrap());
    // "all four": mouse, vjoy, curve, dadz.
    let root = crafted["cases"][6]["root"].as_str().unwrap();
    assert_eq!(sequence_feedback(&model, root, "axis").len(), 3);
    for other in ["button", "hat", "key", "", "nonsense"] {
        assert!(sequence_feedback(&model, root, other).is_empty(), "{other}");
    }
}

#[test]
fn the_severity_numbers_are_pythons() {
    assert_eq!(FeedbackKind::Info.value(), 1);
    assert_eq!(FeedbackKind::Warning.value(), 2);
    assert_eq!(FeedbackKind::Error.value(), 3);
}

#[test]
fn a_missing_root_has_no_warnings() {
    let model = load(ACTIONS_ALL);
    assert!(sequence_feedback(&model, "no-such-action", "axis").is_empty());
}

const SHARED: &str = r#"<?xml version="1.0" ?>
<profile version="16"><inputs></inputs>
<settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings>
<modes><mode>Default</mode></modes>
<library>
<action id="a0000000-0000-4000-8000-000000000001" type="root"><actions><action-id>c0000000-0000-4000-8000-000000000001</action-id></actions></action>
<action id="c0000000-0000-4000-8000-000000000001" type="condition"><true-actions><action-id>c0000000-0000-4000-8000-000000000001</action-id><action-id>d0000000-0000-4000-8000-000000000001</action-id></true-actions><false-actions></false-actions></action>
<action id="d0000000-0000-4000-8000-000000000001" type="response-curve"></action>
</library></profile>"#;

#[test]
fn an_action_used_twice_in_a_row_is_walked_twice() {
    // The same action twice in one list is not a loop: both places are on the path.
    let model = load(
        &SHARED
            .replace(
                "<true-actions><action-id>c0000000-0000-4000-8000-000000000001</action-id><action-id>d0000000-0000-4000-8000-000000000001</action-id></true-actions>",
                "<true-actions><action-id>d0000000-0000-4000-8000-000000000001</action-id><action-id>d0000000-0000-4000-8000-000000000001</action-id></true-actions>",
            ),
    );
    let paths = extract_sequences(&model, "a0000000-0000-4000-8000-000000000001");
    assert!(paths.iter().any(|p| p.len() == 4), "{paths:?}");
}
