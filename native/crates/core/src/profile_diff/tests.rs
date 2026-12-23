// SPDX-License-Identifier: GPL-3.0-only

//! The profile compare (13 S150). Every test fails on the old code: `profile_diff` did not
//! exist (the tests do not compile there).

use super::*;

const STICK: &str = "stick";

/// An input on button `id` in mode Default whose root action `root` holds the action `child`.
fn input(id: u32, root: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
         <mode>Default</mode><input-id>{id}</input-id><action-configuration>\
         <root-action>{root}</root-action><behavior>button</behavior>\
         </action-configuration></input>"
    )
}

/// A root action `root` listing the actions `children` (id, button text).
fn actions(root: &str, children: &[(&str, &str)]) -> String {
    let mut text = format!("<action id=\"{root}\" type=\"root\"><actions>");
    for (id, _) in children {
        text.push_str(&format!("<action-id>{id}</action-id>"));
    }
    text.push_str("</actions></action>");
    for (id, button) in children {
        text.push_str(&format!(
            "<action id=\"{id}\" type=\"remap\"><button>{button}</button></action>"
        ));
    }
    text
}

fn profile(inputs: &str, library: &str, modes: &str, settings: &str) -> String {
    format!(
        "<profile version=\"16\"><inputs>{inputs}</inputs><settings>{settings}</settings>\
         <library>{library}</library><modes>{modes}</modes></profile>"
    )
}

const SETTINGS: &str = "<startup-mode>Default</startup-mode>";
const MODES: &str = "<mode>Default</mode>";

fn simple(button: &str) -> String {
    profile(
        &input(20, "r"),
        &actions("r", &[("a1", button)]),
        MODES,
        SETTINGS,
    )
}

fn paths(diff: &Diff) -> Vec<&str> {
    diff.differences.iter().map(|d| d.path.as_str()).collect()
}

#[test]
fn two_profiles_differing_in_one_action_field_answer_that_one_field() {
    let diff = diff_texts(&simple("1"), &simple("2")).unwrap();
    assert_eq!(
        diff.differences,
        vec![Difference {
            path: "modes.Default.bindings[stick/button/20].configs[0].actions[0].button".to_owned(),
            a: Some("1".to_owned()),
            b: Some("2".to_owned()),
        }]
    );
    assert!(diff.same > 0);
}

#[test]
fn the_same_profile_has_no_differences() {
    let diff = diff_texts(&simple("1"), &simple("1")).unwrap();
    assert!(diff.differences.is_empty());
    assert!(diff.same > 0);
}

#[test]
fn action_ids_of_a_profile_are_not_a_difference() {
    let other = profile(
        &input(20, "root-2"),
        &actions("root-2", &[("other-id", "1")]),
        MODES,
        SETTINGS,
    );
    let diff = diff_texts(&simple("1"), &other).unwrap();
    assert!(diff.differences.is_empty(), "{:?}", diff.differences);
}

#[test]
fn an_input_only_one_side_has_is_missing_on_the_other() {
    let two = profile(
        &(input(20, "r") + &input(21, "s")),
        &(actions("r", &[("a1", "1")]) + &actions("s", &[("a2", "7")])),
        MODES,
        SETTINGS,
    );
    let diff = diff_texts(&simple("1"), &two).unwrap();
    let added = diff
        .differences
        .iter()
        .find(|d| d.path == "modes.Default.bindings[stick/button/21].configs[0].actions[0].button")
        .expect("the new input's action is listed");
    assert_eq!((added.a.as_deref(), added.b.as_deref()), (None, Some("7")));
    assert!(
        diff.differences
            .iter()
            .all(|d| d.path.contains("button/21")),
        "{:?}",
        paths(&diff)
    );
}

#[test]
fn a_second_action_and_a_changed_setting_and_mode_are_listed() {
    let changed = profile(
        &input(20, "r"),
        &actions("r", &[("a1", "1"), ("a2", "5")]),
        "<mode>Default</mode><mode parent=\"Default\">Flight</mode>",
        "<startup-mode>Flight</startup-mode>",
    );
    let diff = diff_texts(&simple("1"), &changed).unwrap();
    let list = paths(&diff);
    assert!(list.contains(&"settings.startup-mode"), "{list:?}");
    assert!(list.contains(&"modes.Flight.parent"), "{list:?}");
    assert!(
        list.contains(&"modes.Default.bindings[stick/button/20].configs[0].actions[1].button"),
        "{list:?}"
    );
}

#[test]
fn an_action_no_binding_reaches_is_listed_under_the_library() {
    let loose = |button: &str| {
        profile(
            &input(20, "r"),
            &(actions("r", &[("a1", "1")])
                + &format!("<action id=\"x\" type=\"remap\"><button>{button}</button></action>")),
            MODES,
            SETTINGS,
        )
    };
    let diff = diff_texts(&loose("3"), &loose("4")).unwrap();
    assert_eq!(paths(&diff), vec!["library.x.button"]);
}

#[test]
fn an_unreadable_profile_is_an_error_and_json_has_null_for_a_missing_side() {
    assert!(diff_texts("not xml", &simple("1")).is_err());
    assert!(diff_texts(&simple("1"), "<profile version=\"99\"/>").is_err());
    assert!(diff_texts("<settings/>", &simple("1")).is_err());
    let missing = Difference {
        path: "p".to_owned(),
        a: None,
        b: Some("x".to_owned()),
    };
    assert_eq!(missing.to_json(), json!({"path": "p", "a": null, "b": "x"}));
}
