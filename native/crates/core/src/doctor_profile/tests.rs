// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's profile checks (01 S237). Each test builds a small profile document and fails on
//! today's code: the module does not exist there.

use super::*;
use crate::profile_xml::{parse_element, Binding, Input, Mode};

const STICK: &str = "{4DCB3090-97EC-11EB-8003-444553540000}";

fn element(text: &str) -> Element {
    parse_element(text).unwrap()
}

fn prop_xml(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// A root action holding the given child ids.
fn root(id: &str, children: &[&str]) -> Element {
    let ids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    element(&format!(
        "<action id=\"{id}\" type=\"root\"><actions>{ids}</actions></action>"
    ))
}

fn change_mode(id: &str, kind: &str, targets: &[&str]) -> Element {
    let entries: String = targets
        .iter()
        .map(|t| {
            format!(
                "<target-mode>{}</target-mode>",
                prop_xml("string", "name", t)
            )
        })
        .collect();
    element(&format!(
        "<action id=\"{id}\" type=\"change-mode\">{}{entries}</action>",
        prop_xml("string", "change-type", kind)
    ))
}

fn action(id: &str, kind: &str, props: &[(&str, &str)]) -> Element {
    let body: String = props
        .iter()
        .map(|(name, value)| prop_xml("string", name, value))
        .collect();
    element(&format!(
        "<action id=\"{id}\" type=\"{kind}\">{body}</action>"
    ))
}

fn bind(profile: &mut Profile, mode: &str, input_id: &str, root_id: &str) {
    profile.inputs.push(Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: mode.to_owned(),
        input_id: input_id.to_owned(),
        osc_uid: None,
        bindings: vec![Binding {
            root_action: root_id.to_owned(),
            behavior: "button".to_owned(),
            virtual_button: None,
        }],
        action_name: String::new(),
    });
}

fn modes(profile: &mut Profile, names: &[&str]) {
    profile.modes = names
        .iter()
        .map(|n| Mode {
            name: (*n).to_owned(),
            parent: None,
        })
        .collect();
}

/// Default, Combat and Landing; one binding on Default switches to Combat only.
fn switching_profile() -> Profile {
    let mut p = Profile::default();
    modes(&mut p, &["Default", "Combat", "Landing"]);
    p.library = vec![
        root("r1", &["c1"]),
        change_mode("c1", "Switch", &["Combat"]),
    ];
    bind(&mut p, "Default", "1", "r1");
    p
}

#[test]
fn a_mode_no_binding_reaches_is_found() {
    let found = unreachable_modes(&switching_profile());
    assert_eq!(found, vec!["Landing".to_owned()]);
}

#[test]
fn first_mode_and_startup_mode_count_as_reached() {
    let mut p = switching_profile();
    p.settings = element("<settings><startup-mode>Landing</startup-mode></settings>");
    assert!(unreachable_modes(&p).is_empty());
}

#[test]
fn cycle_reaches_each_mode_it_lists_and_previous_reaches_none() {
    let mut p = switching_profile();
    p.library[1] = change_mode("c1", "Cycle", &["Default", "Combat", "Landing"]);
    assert!(unreachable_modes(&p).is_empty());
    p.library[1] = change_mode("c1", "Previous", &["Landing"]);
    assert_eq!(
        unreachable_modes(&p),
        vec!["Combat".to_owned(), "Landing".to_owned()]
    );
}

#[test]
fn a_change_mode_action_no_binding_uses_does_not_reach_its_mode() {
    let mut p = switching_profile();
    p.library.push(change_mode("c2", "Switch", &["Landing"]));
    assert_eq!(unreachable_modes(&p), vec!["Landing".to_owned()]);
}

#[test]
fn a_change_mode_below_another_action_reaches_its_mode() {
    let mut p = switching_profile();
    p.library = vec![
        root("r1", &["t1"]),
        element(
            "<action id=\"t1\" type=\"tempo\"><short-actions><action-id>c1</action-id></short-actions></action>",
        ),
        change_mode("c1", "Switch", &["Landing"]),
    ];
    assert_eq!(unreachable_modes(&p), vec!["Combat".to_owned()]);
}

#[test]
fn a_script_mode_variable_reaches_its_mode() {
    let mut p = switching_profile();
    p.scripts = element(&format!(
        "<scripts><script><path>a.py</path><name>a</name><variable type=\"mode\">{}</variable></script></scripts>",
        prop_xml("string", "value", "Landing")
    ));
    assert!(unreachable_modes(&p).is_empty());
}

#[test]
fn actions_with_nothing_chosen_are_found() {
    let mut p = Profile {
        library: vec![
            root("r1", &["m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8"]),
            action("m1", "map-to-vjoy", &[("vjoy-device-id", "1")]),
            change_mode("m2", "Switch", &[]),
            action("m3", "map-to-keyboard", &[]),
            action("m4", "load-profile", &[("load-profile", "")]),
            action("m5", "run-command", &[]),
            action("m6", "play-sound", &[("filename", "  ")]),
            action("m7", "map-to-mouse", &[("mode", "Button")]),
            action("m8", "map-to-logical-device", &[]),
        ],
        ..Profile::default()
    };
    bind(&mut p, "Default", "1", "r1");
    let found = actions_without_target(&p);
    let kinds: Vec<&str> = found.iter().map(|f| f.kind.as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "map-to-vjoy",
            "change-mode",
            "map-to-keyboard",
            "load-profile",
            "run-command",
            "play-sound",
            "map-to-mouse",
            "map-to-logical-device"
        ]
    );
    assert_eq!(found[0].why, "no vJoy output is chosen");
    assert_eq!(found[0].action_id, "m1");
}

#[test]
fn actions_with_a_target_and_unused_actions_are_not_found() {
    let mut p = Profile {
        library: vec![
            root("r1", &["m1", "m2", "m3"]),
            action(
                "m1",
                "map-to-vjoy",
                &[
                    ("vjoy-device-id", "1"),
                    ("vjoy-input-id", "3"),
                    ("vjoy-input-type", "button"),
                ],
            ),
            change_mode("m2", "Unwind", &[]),
            action("m3", "map-to-mouse", &[("mode", "Motion")]),
            // Not used by any binding: not looked at.
            action("m9", "run-command", &[]),
        ],
        ..Profile::default()
    };
    bind(&mut p, "Default", "1", "r1");
    assert!(actions_without_target(&p).is_empty());
}

#[test]
fn a_label_is_carried_to_the_finding() {
    let mut p = Profile {
        library: vec![
            root("r1", &["m1"]),
            element(&format!(
                "<action id=\"m1\" type=\"run-command\">{}</action>",
                prop_xml("string", "action-label", "Start tool")
            )),
        ],
        ..Profile::default()
    };
    bind(&mut p, "Default", "1", "r1");
    let found = actions_without_target(&p);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].label, "Start tool");
}

#[test]
fn a_clean_profile_has_no_findings() {
    assert!(unreachable_modes(&Profile::default()).is_empty());
    assert!(actions_without_target(&Profile::default()).is_empty());
}
