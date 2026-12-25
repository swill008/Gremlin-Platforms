// SPDX-License-Identifier: GPL-3.0-only

//! The flow type (contract A 5.1): open ends and their numbers (16 S180), Fits (16 S167), the
//! normal form (16 S181, S182, S184; A 3.3) and the rules of a kept flow (A 3.4).

use crate::action_library::{number_open_ends, FlowFault, FlowOscTarget, OpenEnd, SavedFlow};
use crate::event::InputType;
use crate::file_refs::is_unlinked;
use crate::flow::{connections_of, place_of, Place};
use crate::profile_xml::Element;

use super::support::{element, flow, kind, places, press, tempo, vjoy};

fn value_of(b: &Element, name: &str) -> String {
    crate::action_write::first_property(b, name)
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default()
}

fn child_tags(b: &Element) -> Vec<String> {
    b.elements().map(|e| e.tag.clone()).collect()
}

#[test]
fn open_ends_are_numbered_left_to_right_then_top_down() {
    let got = number_open_ends(vec![
        ("right".to_owned(), Place { x: 200, y: 0 }),
        ("low".to_owned(), Place { x: 0, y: 100 }),
        ("high".to_owned(), Place { x: 0, y: 0 }),
    ]);
    assert_eq!(
        got,
        vec![
            OpenEnd {
                n: 1,
                to: "high".to_owned()
            },
            OpenEnd {
                n: 2,
                to: "low".to_owned()
            },
            OpenEnd {
                n: 3,
                to: "right".to_owned()
            },
        ]
    );
}

#[test]
fn two_outside_connections_into_one_box_are_two_open_ends() {
    let got = number_open_ends(vec![
        ("b1".to_owned(), Place { x: 10, y: 20 }),
        ("b1".to_owned(), Place { x: 10, y: 20 }),
    ]);
    assert_eq!(
        got,
        vec![
            OpenEnd {
                n: 1,
                to: "b1".to_owned()
            },
            OpenEnd {
                n: 2,
                to: "b1".to_owned()
            },
        ]
    );
}

#[test]
fn a_flow_fits_what_every_box_its_open_ends_lead_into_accepts() {
    let one = |k: &str| flow("x", vec![kind("a", k, &[])], &[(1, "a")]);
    let tempo_only = one("tempo");
    assert!(tempo_only.fits(InputType::JoystickButton));
    assert!(!tempo_only.fits(InputType::JoystickAxis));
    assert_eq!(tempo_only.fits_inputs(), vec![InputType::JoystickButton]);

    let curve = one("response-curve");
    assert!(curve.fits(InputType::JoystickAxis));
    assert_eq!(curve.fits_inputs(), vec![InputType::JoystickAxis]);

    let both = flow(
        "x",
        vec![kind("a", "tempo", &[]), kind("b", "response-curve", &[])],
        &[(1, "a"), (2, "b")],
    );
    assert!(both.fits_inputs().is_empty());

    let condition = one("condition");
    assert_eq!(
        condition.fits_inputs(),
        vec![
            InputType::JoystickButton,
            InputType::JoystickAxis,
            InputType::JoystickHat
        ]
    );

    let no_open_end = flow("x", vec![kind("a", "tempo", &[])], &[]);
    assert!(no_open_end.fits(InputType::JoystickAxis));
    assert_eq!(no_open_end.fits_inputs().len(), 3);
}

#[test]
fn normalized_keeps_no_lane_no_ignored_hint_and_no_connection_out_of_the_flow() {
    let t = element(
        r#"<action id="t" type="tempo"><place x="0" y="0"/><connect id="out1" point="short" to="elsewhere"/><connect id="in1" point="short" to="v"/><lane mode="Landing"/><ignore-hint kind="outputTwice"/></action>"#,
    );
    let got = flow("x", vec![t, vjoy("v", 1, None)], &[(1, "t")]).normalized(&places());
    let first = &got.boxes[0];
    assert_eq!(child_tags(first), vec!["place", "connect"]);
    let connections = connections_of(first);
    assert_eq!(connections.len(), 1);
    assert_eq!(connections[0].to, "b2");
    assert_eq!(connections[0].point, "short");
    assert_eq!(
        connections[0].order, 1,
        "the kept connection's number closes up"
    );
    assert_eq!(got.check(), Ok(()));
}

#[test]
fn normalized_gives_local_ids_and_places_from_zero() {
    let input = flow(
        "x",
        vec![
            tempo(
                "0a3f-tempo",
                Some((340, 120)),
                &[
                    ("conn-9", "short", "77-short"),
                    ("conn-4", "long", "88-long"),
                ],
            ),
            vjoy("77-short", 1, Some((560, 60))),
            vjoy("88-long", 2, None),
        ],
        &[(1, "0a3f-tempo")],
    );
    let got = input.normalized(&places());
    let ids: Vec<&str> = got
        .boxes
        .iter()
        .map(|b| b.attribute("id").unwrap())
        .collect();
    assert_eq!(ids, vec!["b1", "b2", "b3"]);
    let connections = got.connections();
    let named: Vec<(&str, &str)> = connections
        .iter()
        .map(|c| (c.id.as_str(), c.to.as_str()))
        .collect();
    assert_eq!(named, vec![("c1", "b2"), ("c2", "b3")]);
    assert_eq!(
        got.open_ends,
        vec![OpenEnd {
            n: 1,
            to: "b1".to_owned()
        }]
    );
    assert_eq!(place_of(&got.boxes[0]), Some(Place { x: 0, y: 60 }));
    assert_eq!(place_of(&got.boxes[1]), Some(Place { x: 220, y: 0 }));
    assert_eq!(
        place_of(&got.boxes[2]),
        None,
        "an unplaced box stays unplaced"
    );
    assert_eq!(got.normalized(&places()), got, "idempotent");
}

#[test]
fn a_run_command_and_a_load_profile_keep_only_the_path_unlinked() {
    let run = element(
        r#"<action id="r" type="run-command"><property type="string"><name>executable</name><value>C:\Users\Zed\tools\x.exe</value></property><property type="string"><name>arguments</name><value>--log C:\Users\Zed\x.log</value></property></action>"#,
    );
    let load = element(
        r#"<action id="l" type="load-profile"><property type="string"><name>load-profile</name><value>C:\Users\Zed\Documents\Gremlin\profiles\b.xml</value></property></action>"#,
    );
    let got = flow("x", vec![run, load], &[]).normalized(&places());
    let executable = value_of(&got.boxes[0], "executable");
    let profile = value_of(&got.boxes[1], "load-profile");
    assert_eq!(executable, r"<unlinked><user>\tools\x.exe");
    assert_eq!(value_of(&got.boxes[0], "arguments"), r"--log <user>\x.log");
    assert_eq!(profile, r"<unlinked><profiles>\b.xml");
    assert!(is_unlinked(&executable) && is_unlinked(&profile));
    assert_eq!(got.normalized(&places()), got, "idempotent");
}

fn send_osc(id: &str, target: &str) -> Element {
    element(&format!(
        r#"<action id="{id}" type="send-osc"><property type="string"><name>target</name><value>{target}</value></property><property type="string"><name>address</name><value>/gear</value></property></action>"#
    ))
}

fn osc_row(id: &str, name: &str) -> FlowOscTarget {
    FlowOscTarget {
        id: id.to_owned(),
        name: name.to_owned(),
        host: "192.168.1.20".to_owned(),
        port: 8001,
    }
}

#[test]
fn normalized_keeps_only_the_osc_targets_a_box_names_once_each() {
    let mut input = flow(
        "x",
        vec![
            send_osc("s1", "reply"),
            send_osc("s2", "a1"),
            send_osc("s3", "a1"),
        ],
        &[],
    );
    input.osc_targets = vec![
        osc_row("zz", "Nobody's"),
        osc_row("a1", "Mixer"),
        osc_row("a1", "Mixer again"),
        osc_row("reply", "Reply"),
    ];
    let got = input.normalized(&places());
    assert_eq!(got.osc_targets, vec![osc_row("a1", "Mixer")]);
    assert_eq!(got.check(), Ok(()));
    assert_eq!(got.normalized(&places()), got, "idempotent");

    let mut twice = got.clone();
    twice.osc_targets.push(osc_row("a1", "Mixer again"));
    assert_eq!(
        twice.check(),
        Err(FlowFault::SameOscTarget("a1".to_owned()))
    );
    let mut no_id = got;
    no_id.osc_targets = vec![osc_row(" ", "No id")];
    assert_eq!(no_id.check(), Err(FlowFault::OscTargetNoId));
}

#[test]
fn a_flow_with_a_loop_without_a_wait_box_breaks_the_rules() {
    let looped = flow(
        "x",
        vec![
            kind("a", "smart-toggle", &["b"]),
            kind("b", "smart-toggle", &["a"]),
        ],
        &[(1, "a")],
    );
    assert_eq!(looped.check(), Err(FlowFault::LoopWithoutWait));
    let through_wait = flow(
        "x",
        vec![kind("a", "smart-toggle", &["w"]), kind("w", "wait", &["a"])],
        &[(1, "a")],
    );
    assert_eq!(through_wait.check(), Ok(()));
}

#[test]
fn a_kept_flow_names_known_actions_and_boxes_it_holds() {
    let ok = press("Toggle");
    assert_eq!(ok.check(), Ok(()));
    let mut unnamed = ok.clone();
    unnamed.name = " \n ".to_owned();
    assert_eq!(unnamed.check(), Err(FlowFault::NoName));
    let unknown = flow("x", vec![kind("a", "future-gizmo", &[])], &[]);
    assert_eq!(
        unknown.check(),
        Err(FlowFault::UnknownAction("future-gizmo".to_owned()))
    );
    let same = flow(
        "x",
        vec![kind("a", "tempo", &[]), kind("a", "tempo", &[])],
        &[],
    );
    assert_eq!(same.check(), Err(FlowFault::SameId("a".to_owned())));
    let dangling = flow("x", vec![kind("a", "smart-toggle", &["b9"])], &[]);
    assert_eq!(dangling.check(), Err(FlowFault::Dangling("b9".to_owned())));
    let gap = flow("x", vec![kind("a", "tempo", &[])], &[(1, "a"), (3, "a")]);
    assert_eq!(gap.check(), Err(FlowFault::OpenEndNumbers));
    let outside = flow("x", vec![kind("a", "tempo", &[])], &[(1, "zz")]);
    assert_eq!(
        outside.check(),
        Err(FlowFault::OpenEndDangling("zz".to_owned()))
    );
}

#[test]
fn normalized_cuts_the_name_to_one_line_of_40() {
    let mut long = press("x");
    long.name = format!("  First line\nsecond {}", "y".repeat(60));
    let got = long.normalized(&places());
    assert_eq!(got.name.chars().count(), 40);
    assert!(got.name.starts_with("First line second y"));
    let _: &SavedFlow = &got;
}

#[test]
fn only_a_device_that_isnt_built_in_or_vjoy_is_a_stick() {
    // Review s2 finding 1, the lead: one "is a stick" rule for the cut, the copy and the plan;
    // the Keyboard, the Logical Device, OSC and vJoy are no stick.
    use crate::action_library::flow::is_stick;
    use crate::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC};
    let stick = "{11111111-1111-4111-8111-11111111ABCD}";
    assert!(is_stick(stick, "T.16000M"));
    assert!(is_stick(stick, ""), "a stick the device list doesn't name");
    for fixed in [UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC] {
        assert!(!is_stick(fixed, ""), "{fixed}");
        assert!(
            !is_stick(&fixed.to_uppercase(), "Anything"),
            "{fixed} in capitals"
        );
        assert!(!is_stick(&format!("{{{fixed}}}"), ""), "{fixed} in braces");
    }
    assert!(
        !is_stick(stick, "vJoy Device"),
        "a vJoy, by the profile's name for it"
    );
    assert!(!is_stick("", "T.16000M"), "no device");
    assert!(!is_stick("  ", ""), "no device");
}

#[test]
fn normalized_keeps_only_the_osc_input_rows_a_box_names_once_each() {
    // The lead (2026-12-24): the flow keeps a row for each OSC input its boxes name; by uid,
    // else by type and number.
    use super::support::{osc_row, osc_test};
    let mut f = press("Osc");
    f.boxes.push(osc_test("b4", "button", 5, "u-fader"));
    f.boxes.push(osc_test("b5", "button", 5, "u-fader"));
    f.boxes.push(osc_test("b6", "axis", 2, ""));
    let fader = osc_row("u-fader", "button", 9, "/fader/1");
    let knob = osc_row("u-knob", "axis", 2, "/knob/2");
    let unused = osc_row("u-unused", "button", 1, "/unused");
    f.osc_inputs = vec![unused, knob.clone(), fader.clone()];
    let got = f.normalized(&places());
    assert_eq!(
        got.osc_inputs,
        vec![fader, knob],
        "named ones, once each, box order"
    );
    assert_eq!(got.normalized(&places()), got, "idempotent");
    assert!(press("None").normalized(&places()).osc_inputs.is_empty());
}

#[test]
fn a_flow_keeps_its_leaders_looks_and_their_spines_move_with_the_places() {
    // To-do 272 (16 S181): a look travels with its <connect> into a saved flow, and the places
    // from 0 take the spines along. Fails on the old code: there was no look, and nothing
    // moved spines, so a bend point would sit far off its boxes in the flow.
    let mut tempo_box = tempo("t", Some((340, 120)), &[("conn-9", "short", "v")]);
    let mut look = crate::flow::LeaderLook {
        weight: 30,
        ..crate::flow::LeaderLook::default()
    };
    look.spines.push(crate::flow::Spine {
        x: 400,
        y: 100,
        shape: crate::flow::Shape::Curved,
    });
    assert!(crate::flow::set_look(&mut tempo_box, "conn-9", &look));
    let input = flow("x", vec![tempo_box, vjoy("v", 1, Some((560, 60)))], &[]);
    let got = input.normalized(&places());
    let kept = &connections_of(&got.boxes[0])[0].look;
    assert_eq!(kept.weight, 30);
    assert_eq!((kept.spines[0].x, kept.spines[0].y), (60, 40));
}
