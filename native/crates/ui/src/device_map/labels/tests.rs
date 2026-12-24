// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/labels_golden.json` was made by running the real
//! The old device_map_labels code (saved answers, kept by hand) over fake profile objects built
//! from the same description this test reads.

use serde_json::{json, Value};

use super::*;

const GOLDEN: &str = include_str!("../testdata/labels_golden.json");

fn profile_of(spec: &Value) -> LabelProfile {
    profile_from_json(spec).unwrap()
}

#[test]
fn labels_match_the_saved_answers() {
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
fn mode_order_and_texts_match_the_saved_answers() {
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
            binding_text(&action_of(&t["action"])),
            t["text"].as_str().unwrap(),
            "{t}"
        );
    }
}

const STICK: &str = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9";

/// A profile with Default and its child Combat, `bindings`: (mode, button, the actions of its
/// one sequence as JSON), the boxes a start reaches in order (no root entry, 16 S4).
fn bound(bindings: &[(&str, i64, &str)]) -> LabelProfile {
    let items: Vec<Value> = bindings
        .iter()
        .map(|(mode, button, actions)| {
            let walked: Value = serde_json::from_str(actions).unwrap();
            json!({"mode": mode, "kind": "btn", "input_id": button, "sequences": [walked]})
        })
        .collect();
    profile_of(&json!({
        "modes": [{"value": "Default", "parent": ""}, {"value": "Combat", "parent": "Default"}],
        "inputs": {STICK: items},
    }))
}

fn pool(profile: &LabelProfile, button: i64) -> String {
    pool_text(Some(profile), STICK, Kind::Button, button)
}

/// The pool's text of button 1 bound in Default to `actions`.
fn pool_of(actions: &str) -> String {
    pool(&bound(&[("Default", 1, actions)]), 1)
}

/// 07 G12 (user, question 5 a): the chip label and the pool's text of a binding come from one
/// binding text. Old code: two producers; the pool's (`chips.rs` `output_labels`) named the
/// action's type ("Map to Keyboard", "Description", "Change Mode", "Text to Speech", "Pause
/// and Resume") where the chip said "Left Shift+a", "Gear up", "→ Combat", "Say “Hi”",
/// "Pause / resume". (`pool_text` is new: this test does not build on the old code.)
#[test]
fn the_chips_and_the_pool_use_the_same_binding_text() {
    let profile = bound(&[
        (
            "Default",
            1,
            r#"[{"tag": "map-to-keyboard", "keys": ["Left Shift", "a"]}]"#,
        ),
        (
            "Default",
            2,
            r#"[{"tag": "description", "description": "Gear up"}]"#,
        ),
        (
            "Default",
            3,
            r#"[{"tag": "change-mode", "change_type": "Switch", "target_modes": ["Combat"]}]"#,
        ),
        ("Default", 4, r#"[{"tag": "text-to-speech", "text": "Hi"}]"#),
        ("Default", 5, r#"[{"tag": "pause-resume"}]"#),
        (
            "Default",
            6,
            r#"[{"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"}]"#,
        ),
    ]);
    let chips = action_labels(Some(&profile), STICK, "Default", false, true);
    assert_eq!(chips.len(), 6, "{chips:?}");
    for (key, label) in &chips {
        let button: i64 = key.trim_start_matches("btn:").parse().unwrap();
        assert_eq!(&pool(&profile, button), label, "{key}");
    }
}

/// Changed pool text: a Description is found by its text. Old code: "Description".
#[test]
fn the_pool_finds_a_description_by_its_text() {
    let text = pool_of(r#"[{"tag": "description", "description": " Gear up "}]"#);
    assert_eq!(text, "Gear up");
}

/// Changed pool text: Map to Keyboard is found by its keys. Old code: "Map to Keyboard".
#[test]
fn the_pool_finds_a_key_press_by_its_keys() {
    let text = pool_of(r#"[{"tag": "map-to-keyboard", "keys": ["Left Shift", "a"]}]"#);
    assert_eq!(text, "Left Shift+a");
}

/// Changed pool text: Change Mode is found by where it goes. Old code: "Change Mode".
#[test]
fn the_pool_finds_a_mode_change_by_its_target() {
    let switch = r#"[{"tag": "change-mode", "change_type": "Switch", "target_modes": ["Combat"]}]"#;
    assert_eq!(pool_of(switch), "\u{2192} Combat");
    let cycle = r#"[{"tag": "change-mode", "change_type": "Cycle", "target_modes": ["A", "B"]}]"#;
    assert_eq!(pool_of(cycle), "Cycle A/B");
}

/// Changed pool text: Text to Speech is found by what it says. Old code: "Text to Speech".
#[test]
fn the_pool_finds_speech_by_what_it_says() {
    let text = pool_of(r#"[{"tag": "text-to-speech", "text": "Gear up"}]"#);
    assert_eq!(text, "Say \u{201c}Gear up\u{201d}");
}

/// Changed pool text: actions with a fixed short word use it. Old code: the type's name
/// ("Pause and Resume", "Map to Mouse", "Play Sound").
#[test]
fn the_pool_uses_the_fixed_short_words() {
    let text =
        pool_of(r#"[{"tag": "pause-resume"}, {"tag": "map-to-mouse"}, {"tag": "play-sound"}]"#);
    assert_eq!(text, "Pause / resume + Mouse + Sound");
}

/// Changed pool text: vJoy / Xbox come from the action's own destination text, in the walk's
/// order with the other actions; one that can't be read is found by its type's name. Old code:
/// the outputs from the uses first, then the other actions; an unreadable one left out.
#[test]
fn the_pool_lists_outputs_where_the_binding_has_them() {
    let text = pool_of(
        r#"[{"tag": "description", "description": "Note"},
            {"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"},
            {"tag": "map-to-xbox", "dest_label": ""}]"#,
    );
    assert_eq!(text, "Note + vJoy 1 B5 + Map to Xbox");
}

/// Changed pool text: every mode's text once, not once per mode. Old code: each mode's text
/// joined again ("vJoy 1 B5 + vJoy 1 B5 + vJoy 2 B1").
#[test]
fn the_pool_says_each_text_once_over_all_modes() {
    let profile = bound(&[
        (
            "Default",
            1,
            r#"[{"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"}]"#,
        ),
        (
            "Combat",
            1,
            r#"[{"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"},
                {"tag": "map-to-vjoy", "dest_label": "vJoy 2 B1"}]"#,
        ),
    ]);
    assert_eq!(pool(&profile, 1), "vJoy 1 B5 + vJoy 2 B1");
}

/// Kept: an action with no short text of its own (Response Curve, Deadzone) is still found by
/// its type's name, while the chip label leaves it out.
#[test]
fn the_pool_keeps_actions_without_a_short_text_searchable() {
    let actions = r#"[{"tag": "response-curve"}, {"tag": "dual-axis-deadzone"}]"#;
    let profile = bound(&[("Default", 1, actions)]);
    assert_eq!(pool(&profile, 1), "Response Curve + Dual Axis Deadzone");
    assert!(action_labels(Some(&profile), STICK, "Default", false, true).is_empty());
}

/// 16 S4: a walk is the boxes a start reaches, with no root entry first. One real action is
/// "something to run"; an empty walk (a start with no connection) is not, and leaves the parent
/// mode's binding in place. A pin: it also holds on today's code (which skips `tag == "root"`);
/// it is the check that `has_actions` stays right once the walks carry no root entry.
#[test]
fn a_walk_with_no_root_entry_counts_as_actions() {
    let one = bound(&[(
        "Default",
        1,
        r#"[{"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"}]"#,
    )]);
    assert_eq!(
        action_labels(Some(&one), STICK, "Default", false, true),
        vec![("btn:1".to_owned(), "vJoy 1 B5".to_owned())]
    );
    // The child's own empty start leaves the parent's binding in place (a child without
    // actions inherits).
    let inherited = bound(&[
        (
            "Default",
            1,
            r#"[{"tag": "map-to-vjoy", "dest_label": "vJoy 1 B5"}]"#,
        ),
        ("Combat", 1, "[]"),
    ]);
    assert_eq!(
        action_labels(Some(&inherited), STICK, "Combat", false, true),
        vec![("btn:1".to_owned(), "vJoy 1 B5".to_owned())]
    );
}
