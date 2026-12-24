// SPDX-License-Identifier: GPL-3.0-only

//! Used twice, the one owner (contract G 5.1's `used_twice::tests`, built by EDIT-CORE in
//! Stage 2; edit-on-chart contract 5.2). The groups, Health's sentences made from them, and the
//! outputs that are not counted (G-Q1 b, Q8 a).

use std::collections::BTreeSet;

use serde_json::Value;

use super::super::tests::{fake_from, Fake, EXPECTED, MACRO_OSC_PROFILE, PROFILE};
use super::super::{compute, rows_of, Reference, Row, RowFindings};
use super::*;
use crate::event::UUID_KEYBOARD;
use crate::profile_xml::Profile;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// A profile of these inputs (`(mode, button, box ids)`) and boxes, with the modes Default and
/// Combat (Combat's parent is Default).
fn profile(inputs: &[(&str, u32, &[&str])], boxes: &str) -> Profile {
    let mut text = String::from("<profile version=\"17\"><inputs>");
    for (n, (mode, button, to)) in inputs.iter().enumerate() {
        text.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
             <mode>{mode}</mode><input-id>{button}</input-id><binding id=\"s{n}\">\
             <behavior>button</behavior>"
        ));
        for (k, box_id) in to.iter().enumerate() {
            text.push_str(&format!("<connect id=\"c{n}-{k}\" to=\"{box_id}\"/>"));
        }
        text.push_str("</binding></input>");
    }
    text.push_str(&format!(
        "</inputs><library>{boxes}</library><modes><mode>Default</mode>\
         <mode parent=\"Default\">Combat</mode></modes></profile>"
    ));
    crate::profile_xml::read(&text).unwrap()
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn vjoy_box(id: &str, button: u32) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}</action>",
        prop("int", "vjoy-device-id", "1"),
        prop("int", "vjoy-input-id", &button.to_string()),
        prop("input_type", "vjoy-input-type", "button"),
    )
}

/// The boxes of the four outputs that are not counted, one set per id suffix: a key, a mouse
/// button, mouse motion, a Send OSC and a Macro whose step presses a stick's button.
fn uncounted_boxes(n: u32) -> String {
    let key = format!(
        "<action id=\"key{n}\" type=\"map-to-keyboard\"><input>{}{}</input></action>",
        prop("int", "scan-code", "30"),
        prop("bool", "is-extended", "False"),
    );
    let button = format!(
        "<action id=\"mouse{n}\" type=\"map-to-mouse\">{}{}</action>",
        prop("string", "mode", "Button"),
        prop("string", "button", "Left"),
    );
    let motion = format!(
        "<action id=\"motion{n}\" type=\"map-to-mouse\">{}</action>",
        prop("string", "mode", "Motion"),
    );
    let osc = format!(
        "<action id=\"osc{n}\" type=\"send-osc\">{}{}{}</action>",
        prop("string", "target", "t1"),
        prop("string", "target-name", "Mixer"),
        prop("string", "address", "/gear/down"),
    );
    let step = format!(
        "<action id=\"macro{n}\" type=\"macro\"><macro-action type=\"joystick\">{}{}{}{}</macro-action></action>",
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", "7"),
        prop("bool", "value", "True"),
    );
    [key, button, motion, osc, step].concat()
}

fn uncounted_ids(n: u32) -> Vec<String> {
    ["key", "mouse", "motion", "osc", "macro"]
        .iter()
        .map(|kind| format!("{kind}{n}"))
        .collect()
}

/// A row of Button `button` sending to `target` in `mode`, as Health's rows hold it.
fn row(button: u32, mode: &str, target: Target, shown: &str) -> Row {
    Row {
        source: "open".to_owned(),
        source_name: "Hornet".to_owned(),
        source_path: String::new(),
        device_guid: STICK.to_owned(),
        device_name: "Stick".to_owned(),
        mode: mode.to_owned(),
        input_type: "button".to_owned(),
        input_id: button.to_string(),
        binding_index: 0,
        action_tag: "map-to-vjoy".to_owned(),
        path: vec![format!("box{button}")],
        inherited_from: String::new(),
        targets: vec![shown.to_owned()],
        target_keys: vec![target.clone()],
        references: vec![Reference::sends(target)],
        unlinked: None,
    }
}

fn vjoy(button: i64) -> Target {
    Target::Vjoy(1, "button".to_owned(), button)
}

fn used_twice_texts(found: &[RowFindings]) -> Vec<(usize, String)> {
    found
        .iter()
        .flat_map(|f| {
            f.findings
                .iter()
                .filter(|x| x.check == "usedTwice")
                .map(move |x| (f.index, x.why.clone()))
        })
        .collect()
}

/// A row of a group: its box (`path[0]`), its input id and the mode it is inherited from.
type Member = (String, String, String);
/// A group: its mode, output, text and rows.
type Seen = (String, Target, String, Vec<Member>);

/// Contract G 5.1: one group per (source, mode, output) with its rows, each row naming its box
/// (`path[0]`) and input; the binding a child mode inherits is a row of the child mode's group.
#[test]
fn groups_name_each_box_and_input_of_one_output_in_one_mode() {
    let boxes = [vjoy_box("v1", 5), vjoy_box("v2", 5), vjoy_box("v3", 6)].concat();
    let profile = profile(
        &[
            ("Default", 1, &["v1"]),
            ("Default", 2, &["v2"]),
            ("Combat", 3, &["v3"]),
        ],
        &boxes,
    );
    let rows = rows_of(&profile, "open", "p", "", &Fake::default());
    let groups = used_twice_groups(&rows);
    let seen: Vec<Seen> = groups
        .iter()
        .map(|g| {
            let members = g
                .rows
                .iter()
                .map(|&i| {
                    let r = &rows[i];
                    (
                        r.path[0].clone(),
                        r.input_id.clone(),
                        r.inherited_from.clone(),
                    )
                })
                .collect();
            (g.mode.clone(), g.target.clone(), g.shown.clone(), members)
        })
        .collect();
    let member = |b: &str, i: &str, from: &str| (b.to_owned(), i.to_owned(), from.to_owned());
    assert_eq!(
        seen,
        [
            (
                "Default".to_owned(),
                vjoy(5),
                "vJoy 1 Button 5".to_owned(),
                vec![member("v1", "1", ""), member("v2", "2", "")]
            ),
            (
                "Combat".to_owned(),
                vjoy(5),
                "vJoy 1 Button 5".to_owned(),
                vec![member("v1", "1", "Default"), member("v2", "2", "Default")]
            ),
        ]
    );
    // Button 3's vJoy 1 Button 6 is in use, by one input only: not Used twice.
    assert!(outputs_in_use(&rows)
        .iter()
        .any(|g| g.target == vjoy(6) && g.rows.len() == 1));
}

/// 01 S161: the sentence of every Used twice row of the saved answers' situations is Health's
/// sentence for it, made from the groups: every row of a group has it, no row outside one has
/// one, and vJoy, Xbox and Logical Device outputs are each among them.
#[test]
fn used_twice_sentences_are_unchanged() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut kinds = BTreeSet::new();
    for (name, scenario) in expected.as_object().unwrap() {
        let fake = fake_from(&scenario["spec"]);
        let (text, stem) = match scenario["spec"]["profile"].as_str() {
            Some("macro_osc.xml") => (MACRO_OSC_PROFILE, "macro_osc"),
            _ => (PROFILE, "actions_all"),
        };
        let profile = crate::profile_xml::read(text.trim_start_matches('\u{feff}')).unwrap();
        let rows = rows_of(&profile, "open", stem, "", &fake);
        let ours = used_twice_texts(&compute(&rows, &fake));
        let saved: Vec<(usize, String)> = scenario["rows"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .flat_map(|(i, row)| {
                row["findings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|f| f[0] == "usedTwice")
                    .map(move |f| (i, f[1].as_str().unwrap().to_owned()))
            })
            .collect();
        assert_eq!(ours, saved, "{name}");
        let in_groups: BTreeSet<usize> = used_twice_groups(&rows)
            .iter()
            .inspect(|g| {
                kinds.insert(match g.target {
                    Target::Vjoy(..) => "vjoy",
                    Target::Xbox(..) => "xbox",
                    _ => "logical",
                });
            })
            .flat_map(|g| g.rows.clone())
            .collect();
        let with_sentence: BTreeSet<usize> = ours.iter().map(|(i, _)| *i).collect();
        assert_eq!(in_groups, with_sentence, "{name}");
    }
    assert_eq!(
        kinds,
        BTreeSet::from(["logical", "vjoy", "xbox"]),
        "each counted kind is in the situations"
    );
}

/// G-Q1 b, Q8 a: two inputs sending to one key, one mouse button, mouse motion, one OSC target's
/// address and (a Macro's step) one stick button, in one mode, are not Used twice. Two inputs to
/// one vJoy button beside them still are. Fails on the old code: Health counted every
/// `sends-output` (`health.rs:911-955`), so all twelve rows were Used twice.
#[test]
fn keys_mouse_osc_and_a_macros_joystick_step_are_not_used_twice() {
    let boxes = [
        uncounted_boxes(1),
        uncounted_boxes(2),
        vjoy_box("v1", 5),
        vjoy_box("v2", 5),
    ]
    .concat();
    let mut one: Vec<String> = uncounted_ids(1);
    one.push("v1".to_owned());
    let mut two: Vec<String> = uncounted_ids(2);
    two.push("v2".to_owned());
    let one: Vec<&str> = one.iter().map(String::as_str).collect();
    let two: Vec<&str> = two.iter().map(String::as_str).collect();
    let profile = profile(&[("Combat", 1, &one), ("Combat", 2, &two)], &boxes);
    let fake = Fake::default();
    let rows = rows_of(&profile, "open", "p", "", &fake);
    assert_eq!(rows.len(), 12, "six boxes per input");
    let found = compute(&rows, &fake);
    let tagged: Vec<&str> = used_twice_texts(&found)
        .into_iter()
        .map(|(i, _)| rows[i].path[0].as_str())
        .collect();
    assert_eq!(tagged, ["v1", "v2"]);
    for row in rows
        .iter()
        .filter(|r| r.path[0] != "v1" && r.path[0] != "v2")
    {
        let target = &row.references[0].target;
        assert!(!counted_by_hint(target), "{target:?}");
    }
    let keyboard = Target::Input(guid_key(UUID_KEYBOARD), "key".to_owned(), "x".to_owned());
    assert!(!counted_by_hint(&keyboard));
    let logical = Target::Input(
        guid_key(UUID_LOGICAL_DEVICE),
        "button".to_owned(),
        "4".to_owned(),
    );
    assert!(counted_by_hint(&logical));
    assert!(counted_by_hint(&Target::Xbox(1, "b".to_owned())));
    assert_eq!(used_twice_groups(&rows).len(), 1);
}

/// One control sending to vJoy 1 Button 2 is in use (one group, one row) but not Used twice;
/// a second control makes it Used twice. The vJoy list's "used" state reads this (16 S327).
#[test]
fn outputs_in_use_keeps_an_output_one_control_sends_to() {
    let alone = [row(3, "Default", vjoy(2), "vJoy 1 Button 2")];
    let in_use = outputs_in_use(&alone);
    assert_eq!(in_use.len(), 1);
    assert_eq!(in_use[0].rows, [0]);
    assert_eq!(in_use[0].mode, "Default");
    assert_eq!(in_use[0].shown, "vJoy 1 Button 2");
    assert!(used_twice_groups(&alone).is_empty());
    let both = [
        row(3, "Default", vjoy(2), "vJoy 1 Button 2"),
        row(4, "Default", vjoy(2), "vJoy 1 Button 2"),
    ];
    assert_eq!(outputs_in_use(&both).len(), 1);
    assert_eq!(outputs_in_use(&both)[0].rows, [0, 1]);
    assert_eq!(used_twice_groups(&both), outputs_in_use(&both));
    // A key a control sends to is no output in use: it is not counted.
    let key = Target::Input(
        guid_key(UUID_KEYBOARD),
        "key".to_owned(),
        "(30, False)".to_owned(),
    );
    assert!(outputs_in_use(&[row(5, "Default", key, "Keyboard A")]).is_empty());
}
