// SPDX-License-Identifier: GPL-3.0-only

//! `testdata/expected.json` holds saved answers, kept by hand
//! from the old program's `action_analysis.action_sequence_feedback` over a crafted profile (every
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

/// What the old program recorded for a behavior: `[[type, message], ...]` sorted by message.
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
fn every_binding_matches_the_saved_answers() {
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
    // The crafted profile, converted, still reaches the deadzone message; actions_all has none.
    // Its "after it" warnings came from an old list's order (a curve after a Map to vJoy in one
    // list); connections from one point have no "after", so the converted answers have none, and
    // the warnings for a box after a Map to Mouse or a Map to vJoy are checked on their own below.
    assert!(asked >= 100, "{asked}");
    assert!(warned >= 4, "{warned}");
}

#[test]
fn only_an_axis_is_looked_at() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let crafted = &expected["profiles"][0];
    let model = load(crafted["xml"].as_str().unwrap());
    // "all four": mouse, vjoy, curve, dadz; converted, the curve and the deadzone are on one path.
    let root = crafted["cases"][6]["root"].as_str().unwrap();
    assert_eq!(sequence_feedback(&model, root, "axis").len(), 1);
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

const HEAD: &str = r#"<?xml version="1.0" ?>
<profile version="17"><inputs>
<input><device-id>{4DCB3090-97EC-11EB-8003-444553540000}</device-id><input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>axis</behavior><connect id="k1" to="m"/></binding>
</input></inputs>
<settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings>
<modes><mode>Default</mode></modes>
<library>"#;

const MOUSE_AND_VJOY_WARNING: &str = "Actions are executed sequentially, the Map to Mouse action \
         will not be affected by actions after it.";

const VJOY_WARNING: &str = "Actions are executed sequentially, the Map to vJoy action \
         will not be affected by actions after it.";

/// 16 S27, 06 S200: a loop of connections ends the walk (each box once) and the warnings are the
/// ones the boxes give. Fails on today's code: `extract_sequences` has no seen-set, so a loop
/// never ends (and the layout is the old one).
#[test]
fn a_looped_file_finishes_and_counts_each_box_once() {
    let text = format!(
        r#"{HEAD}
<action id="m" type="map-to-mouse"><connect id="k2" point="out" to="c"/></action>
<action id="c" type="response-curve"><connect id="k3" point="out" to="m"/></action>
</library></profile>"#
    );
    let model = load(&text);
    let found = sequence_feedback(&model, "s1", "axis");
    let messages: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(found.len(), 1, "{messages:?}");
    assert_eq!(messages[0], MOUSE_AND_VJOY_WARNING);
}

/// Two connections into one box: the box counts once, and a curve after it on one of the two
/// paths is enough.
#[test]
fn a_box_two_connections_reach_is_counted_once() {
    let text = format!(
        r#"{HEAD}
<action id="m" type="map-to-mouse"><connect id="k2" point="out" to="c"/></action>
<action id="c" type="response-curve"/>
</library></profile>"#
    )
    .replace(
        r#"<connect id="k1" to="m"/>"#,
        r#"<connect id="k1" to="m"/><connect id="k9" to="c"/>"#,
    );
    let model = load(&text);
    assert_eq!(sequence_feedback(&model, "s1", "axis").len(), 1);
}

/// A curve before the Map to Mouse is not a warning (the Map to Mouse is last).
#[test]
fn a_box_before_the_mouse_box_is_no_warning() {
    let text = format!(
        r#"{HEAD}
<action id="m" type="response-curve"><connect id="k2" point="out" to="c"/></action>
<action id="c" type="map-to-mouse"/>
</library></profile>"#
    );
    let model = load(&text);
    assert!(sequence_feedback(&model, "s1", "axis").is_empty());
    // The same two boxes the other way round do warn, so the empty answer above is a judgement.
    let flipped = text
        .replace("response-curve", "TMP")
        .replace("map-to-mouse", "response-curve")
        .replace("TMP", "map-to-mouse");
    let model = load(&flipped);
    assert_eq!(sequence_feedback(&model, "s1", "axis").len(), 1);
}

/// A curve connected from the Map to vJoy box's out point comes after it, so the vJoy warning
/// is given; side by side from the start (as the converted crafted profile has them), nothing
/// comes after the vJoy box and there is none. Fails on code without the vJoy check: no other
/// test reaches it since the crafted answers were converted.
#[test]
fn a_curve_after_the_vjoy_box_warns() {
    let text = format!(
        r#"{HEAD}
<action id="m" type="map-to-vjoy"><connect id="k2" point="out" to="c"/></action>
<action id="c" type="response-curve"/>
</library></profile>"#
    );
    let found = sequence_feedback(&load(&text), "s1", "axis");
    let messages: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(messages, [VJOY_WARNING]);
    assert_eq!(found[0].kind, FeedbackKind::Warning);
    let side_by_side = text
        .replace(r#"<connect id="k2" point="out" to="c"/>"#, "")
        .replace(
            r#"<connect id="k1" to="m"/>"#,
            r#"<connect id="k1" to="m"/><connect id="k9" to="c"/>"#,
        );
    assert!(sequence_feedback(&load(&side_by_side), "s1", "axis").is_empty());
}
