// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's profile checks (01 S237). Each test builds a small profile document and fails on
//! today's code: the module does not exist there.

use super::*;
use crate::flow::BoxConnection;
use crate::profile_xml::{parse_element, Binding, Input, Mode};

const STICK: &str = "{4DCB3090-97EC-11EB-8003-444553540000}";

fn element(text: &str) -> Element {
    parse_element(text).unwrap()
}

fn prop_xml(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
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

/// One binding start on the input, connected to each box of `to`, in order.
fn bind(profile: &mut Profile, mode: &str, input_id: &str, to: &[&str]) {
    let start = format!("start-{mode}-{input_id}");
    let connections = to
        .iter()
        .zip(1u32..)
        .map(|(id, order)| BoxConnection {
            id: format!("{start}-{order}"),
            from: start.clone(),
            point: "out".to_owned(),
            to: (*id).to_owned(),
            order,
            look: crate::flow::LeaderLook::default(),
        })
        .collect();
    profile.inputs.push(Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: mode.to_owned(),
        input_id: input_id.to_owned(),
        osc_uid: None,
        bindings: vec![Binding {
            id: start,
            behavior: "button".to_owned(),
            virtual_button: None,
            note: String::new(),
            place: None,
            gate_places: crate::flow::GatePlaces::default(),
            size: crate::flow::SavedSize::default(),
            gate_sizes: crate::flow::GateSizes::default(),
            gate_leaders: crate::flow::GateLeaders::default(),
            plugin_command: None,
            connections,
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
    p.library = vec![change_mode("c1", "Switch", &["Combat"])];
    bind(&mut p, "Default", "1", &["c1"]);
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
    p.library[0] = change_mode("c1", "Cycle", &["Default", "Combat", "Landing"]);
    assert!(unreachable_modes(&p).is_empty());
    p.library[0] = change_mode("c1", "Previous", &["Landing"]);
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
        element(
            "<action id=\"t1\" type=\"tempo\"><connect id=\"k1\" point=\"short\" to=\"c1\"/></action>",
        ),
        change_mode("c1", "Switch", &["Landing"]),
    ];
    p.inputs.clear();
    bind(&mut p, "Default", "1", &["t1"]);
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
    bind(
        &mut p,
        "Default",
        "1",
        &["m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8"],
    );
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
    bind(&mut p, "Default", "1", &["m1", "m2", "m3"]);
    assert!(actions_without_target(&p).is_empty());
}

#[test]
fn a_label_is_carried_to_the_finding() {
    let mut p = Profile {
        library: vec![element(&format!(
            "<action id=\"m1\" type=\"run-command\">{}</action>",
            prop_xml("string", "action-label", "Start tool")
        ))],
        ..Profile::default()
    };
    bind(&mut p, "Default", "1", &["m1"]);
    let found = actions_without_target(&p);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].label, "Start tool");
}

#[test]
fn a_clean_profile_has_no_findings() {
    assert!(unreachable_modes(&Profile::default()).is_empty());
    assert!(actions_without_target(&Profile::default()).is_empty());
}

/// Leaders and unfinished boxes (to-do 271, 272; L7 a: "the Health list names them"). Fail on the
/// old code: Health had no line for either (there were no loose leaders, and an unfinished box
/// was only named by Save's question).
mod leaders_and_unfinished {
    use std::sync::Arc;

    use super::super::*;
    use crate::profile_model::{ActionRules, LoadContext, ProfileModel};

    const TEXT: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>{4DCB3090-97EC-11EB-8003-444553540000}</device-id>
            <input-type>button</input-type>
            <input-id>2</input-id>
            <mode>Default</mode>
            <binding id="s1">
                <behavior>button</behavior>
                <connect id="c1" to="a1"/>
            </binding>
        </input>
    </inputs>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library>
        <action id="a1" type="play-sound"><property type="string"><name>filename</name><value></value></property></action>
        <action id="a2" type="play-sound"><property type="string"><name>action-label</name><value>Alarm</value></property><property type="string"><name>filename</name><value></value></property><lane mode="Default"/></action>
    </library>
    <modes><mode>Default</mode></modes>
    <leaders>
        <leader id="c9" from="s1" point="out" in-x="610" in-y="350"/>
        <leader id="c8" out-x="5" out-y="6" to="a2"/>
        <leader id="c7" out-x="5" out-y="6" in-x="9" in-y="9"/>
    </leaders>
    <scripts/>
    <devices/>
</profile>
"#;

    fn model() -> ProfileModel {
        let mut rules = ActionRules::new();
        rules.register("play-sound", "Play Sound", |a| {
            let blank = a
                .elements()
                .filter(|e| e.tag == "property")
                .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("filename"))
                .and_then(|p| p.child("value").and_then(Element::text))
                .is_none_or(|t| t.trim().is_empty());
            if blank {
                vec![
                    "Choose a sound file.".to_owned(),
                    "A second problem.".to_owned(),
                ]
            } else {
                Vec::new()
            }
        });
        let ctx = LoadContext {
            rules: Some(Arc::new(rules)),
            ..LoadContext::default()
        };
        ProfileModel::load(TEXT, None, &ctx).unwrap()
    }

    #[test]
    fn each_unfinished_box_is_one_line_with_its_first_problem() {
        assert_eq!(
            unfinished_box_lines(&model()),
            [
                "Unfinished box: Play Sound on Button 2 (Default) - Choose a sound file.",
                "Unfinished box: Alarm in Default - Choose a sound file.",
            ]
        );
    }

    #[test]
    fn each_loose_leader_is_one_line() {
        let m = model();
        assert_eq!(
            loose_leader_lines(m.document()),
            [
                "Loose leader from Button 2 (Default): its input end is free, so it carries nothing.",
                "Loose leader into Alarm: its output end is free, so it carries nothing.",
                "Loose leader: both ends are free, so it carries nothing.",
            ]
        );
    }
}

/// 44 a: Health's "Unfinished and loose parts" names each cut binding, by its control and the
/// gate the detached leader goes into. Fails without the line: a cut was no finding at all.
#[test]
fn each_cut_binding_is_one_health_line() {
    use crate::flow::{Gate, GateCut};
    let mut p = Profile::default();
    modes(&mut p, &["Default"]);
    p.library = vec![action(
        "v1",
        "map-to-vjoy",
        &[
            ("vjoy-device-id", "1"),
            ("vjoy-input-type", "button"),
            ("vjoy-input-id", "1"),
        ],
    )];
    bind(&mut p, "Default", "1", &["v1"]);
    bind(&mut p, "Default", "2", &["v1"]);
    bind(&mut p, "Default", "3", &["v1"]);
    assert!(cut_gate_lines(&p).is_empty());
    p.inputs[0].bindings[0]
        .gate_leaders
        .get_mut(Gate::Claim)
        .cut = Some(GateCut::Gone);
    p.inputs[2].bindings[0].gate_leaders.get_mut(Gate::Mode).cut = Some(GateCut::Gone);
    let lines = cut_gate_lines(&p);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].ends_with(": the leader into its Claim gate is detached."),
        "{lines:?}"
    );
    assert!(lines[0].starts_with(&crate::references::control_word(STICK, "button", "1")));
    assert!(
        lines[1].ends_with(": the leader into its Mode gate is detached."),
        "{lines:?}"
    );
}

/// 40 a: a Claim cut on an Xbox-only path (no Claim gate) has no line while the gate is gone.
#[test]
fn a_claim_cut_on_an_xbox_only_path_has_no_line() {
    use crate::flow::{Gate, GateCut};
    let mut p = Profile::default();
    modes(&mut p, &["Default"]);
    p.library = vec![action(
        "x1",
        "map-to-xbox",
        &[("xbox-device-id", "1"), ("xbox-target", "a")],
    )];
    bind(&mut p, "Default", "1", &["x1"]);
    p.inputs[0].bindings[0]
        .gate_leaders
        .get_mut(Gate::Claim)
        .cut = Some(GateCut::Gone);
    assert!(cut_gate_lines(&p).is_empty());
    p.inputs[0].bindings[0].gate_leaders.get_mut(Gate::Mode).cut = Some(GateCut::Gone);
    assert_eq!(cut_gate_lines(&p).len(), 1);
}
