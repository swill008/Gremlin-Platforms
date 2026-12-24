// SPDX-License-Identifier: GPL-3.0-only

//! `copy_flow` (16 S191, S195; contract D 3.2, 3.3). Every test fails on the A head
//! (`s2/a-store`): there is no `flow_insert` module, so the test build fails.

use std::collections::{BTreeMap, HashSet};

use crate::action_library::{read_gflow, SavedFlow};
use crate::action_write::first_property;
use crate::flow::{connections_of, lane_of, place_of, Lane, Place};
use crate::flow_insert::copy::copy_flow;
use crate::flow_insert::{CopiedFlow, InsertChoices};
use crate::profile_xml::{parse_element, Element, Node};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/flows/short_long_press.gflow");

/// A's golden "Short / long press": b1 Tempo (short -> b2, long -> b3), b2 and b3 Map to vJoy
/// (vJoy 1 buttons 1 and 2); one open end into b1.
fn golden() -> SavedFlow {
    read_gflow(GOLDEN).unwrap().0
}

/// UUIDs from a counter, as the model's id source gives them (`random_uuid`), and the ones given.
fn uuids() -> (
    impl FnMut() -> String,
    std::rc::Rc<std::cell::RefCell<Vec<String>>>,
) {
    let given = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = std::rc::Rc::clone(&given);
    let mut n = 0u32;
    let source = move || {
        n += 1;
        let id = format!("7c1e09a2-0000-4000-8000-{n:012}");
        seen.borrow_mut().push(id.clone());
        id
    };
    (source, given)
}

fn copy(flow: &SavedFlow, choices: &InsertChoices) -> (CopiedFlow, Vec<String>) {
    let (mut source, given) = uuids();
    let copied = copy_flow(flow, &mut source, choices, &BTreeMap::new(), None);
    let given = given.borrow().clone();
    (copied, given)
}

fn id(b: &Element) -> &str {
    b.attribute("id").unwrap()
}

fn setting(b: &Element, name: &str) -> Option<String> {
    first_property(b, name)?.child("value")?.text()
}

fn set_setting(b: &mut Element, name: &str, value: &str) {
    for node in &mut b.children {
        let Node::Element(p) = node else { continue };
        if p.tag == "property" && p.child("name").and_then(Element::text).as_deref() == Some(name) {
            for inner in &mut p.children {
                if let Node::Element(v) = inner {
                    if v.tag == "value" {
                        v.set_text(value);
                    }
                }
            }
        }
    }
}

#[test]
fn inserting_copies_every_box_with_new_uuid_ids() {
    let flow = golden();
    let kept = flow.clone();
    let (copied, given) = copy(&flow, &InsertChoices::default());
    // Three boxes and two connections: five ids, each fresh from the id source, all different.
    assert_eq!(copied.boxes.len(), 3);
    assert_eq!(given.len(), 5);
    assert_eq!(given.iter().collect::<HashSet<_>>().len(), 5);
    let mut used: Vec<String> = copied.boxes.iter().map(|b| id(b).to_owned()).collect();
    for c in copied.boxes.iter().flat_map(connections_of) {
        used.push(c.id.clone());
        assert!(given.contains(&c.to), "{} leads to an old id", c.id);
    }
    used.extend(copied.open_ends.iter().map(|e| e.to.clone()));
    for u in &used {
        assert!(given.contains(u), "{u} is not from the id source");
    }
    // No local id of the file is left anywhere in the boxes.
    for b in &copied.boxes {
        let text = crate::profile_model::actions::et_tostring(b);
        for local in ["\"b1\"", "\"b2\"", "\"b3\"", "\"c1\"", "\"c2\""] {
            assert!(!text.contains(local), "{local} is left in {text}");
        }
    }
    assert_eq!(copied.name, "Short / long press");
    assert_eq!(copied.open_ends.len(), 1);
    assert_eq!(copied.open_ends[0].n, 1);
    assert_eq!(copied.open_ends[0].to, id(&copied.boxes[0]));
    // The source flow is unchanged.
    assert_eq!(flow, kept);
}

#[test]
fn connections_between_boxes_keep_their_numbers() {
    let flow = golden();
    let (copied, _) = copy(&flow, &InsertChoices::default());
    let tempo = &copied.boxes[0];
    let got: Vec<(String, String, u32)> = connections_of(tempo)
        .into_iter()
        .map(|c| (c.point, c.to, c.order))
        .collect();
    assert_eq!(
        got,
        vec![
            ("short".to_owned(), id(&copied.boxes[1]).to_owned(), 1),
            ("long".to_owned(), id(&copied.boxes[2]).to_owned(), 1),
        ]
    );
    // Two connections on one point keep their order too.
    let mut two = flow.clone();
    let b1 = &mut two.boxes[0];
    b1.children
        .retain(|n| !matches!(n, Node::Element(e) if e.tag == "connect"));
    crate::flow::add_connection(b1, "c1", "short", "b3", None);
    crate::flow::add_connection(b1, "c2", "short", "b2", None);
    let (copied, _) = copy(&two, &InsertChoices::default());
    let order: Vec<(String, u32)> = connections_of(&copied.boxes[0])
        .into_iter()
        .map(|c| (c.to, c.order))
        .collect();
    assert_eq!(
        order,
        vec![
            (id(&copied.boxes[2]).to_owned(), 1),
            (id(&copied.boxes[1]).to_owned(), 2),
        ]
    );
}

#[test]
fn the_vjoy_choice_moves_the_boxes_outputs() {
    let mut flow = golden();
    for b in flow.boxes.iter_mut().skip(1) {
        set_setting(b, "vjoy-device-id", "4");
    }
    let choices = InsertChoices {
        outputs: BTreeMap::from([("vJoy 4".to_owned(), "vJoy 1".to_owned())]),
        ..InsertChoices::default()
    };
    let (copied, _) = copy(&flow, &choices);
    for b in &copied.boxes[1..] {
        assert_eq!(setting(b, "vjoy-device-id").as_deref(), Some("1"));
    }
    // The buttons, the Tempo and the places are as they were.
    assert_eq!(
        setting(&copied.boxes[1], "vjoy-input-id").as_deref(),
        Some("1")
    );
    assert_eq!(
        setting(&copied.boxes[2], "vjoy-input-id").as_deref(),
        Some("2")
    );
    assert_eq!(place_of(&copied.boxes[1]), Some(Place { x: 220, y: 0 }));
    // An output sent to itself is left as it is (S195: shown red).
    let itself = InsertChoices {
        outputs: BTreeMap::from([("vJoy 4".to_owned(), "vJoy 4".to_owned())]),
        ..InsertChoices::default()
    };
    let (copied, _) = copy(&flow, &itself);
    for b in &copied.boxes[1..] {
        assert_eq!(setting(b, "vjoy-device-id").as_deref(), Some("4"));
    }
}

#[test]
fn an_inserted_box_is_its_settings_place_connections_and_lane_only() {
    let mut flow = golden();
    // A non-setting child the file could hold (a lane of the source profile) and a connection
    // to a box the flow doesn't hold: neither comes along.
    let lane = Lane {
        mode: "Combat".to_owned(),
        binding: None,
    };
    crate::flow::set_lane(&mut flow.boxes[1], Some(lane));
    crate::flow::add_connection(&mut flow.boxes[0], "c9", "long", "elsewhere", None);
    let (copied, _) = copy(&flow, &InsertChoices::default());
    let b2 = &copied.boxes[1];
    assert_eq!(lane_of(b2), None);
    assert_eq!(connections_of(&copied.boxes[0]).len(), 2);
    // What is left is the box's settings, then its place, then its connections.
    let tags: Vec<&str> = b2.elements().map(|e| e.tag.as_str()).collect();
    assert_eq!(
        tags,
        ["property", "property", "property", "property", "property", "place"]
    );
    let tags: Vec<&str> = copied.boxes[0].elements().map(|e| e.tag.as_str()).collect();
    assert_eq!(
        tags,
        ["property", "property", "property", "property", "place", "connect", "connect"]
    );
    // b3 has no saved place and gets none (laid out when drawn, S99).
    assert_eq!(place_of(&copied.boxes[2]), None);
    // The settings are the saved box's, unchanged.
    let saved = crate::flow::settings_of(&golden().boxes[1]);
    let mut settings = crate::flow::settings_of(b2);
    settings.set_attribute("id", "b2");
    assert_eq!(settings, saved);
}

#[test]
fn a_same_name_osc_target_here_takes_the_profiles_id() {
    // 09 S200: the plan found the flow's target "a1b2c3" here under the id "here-7" (same name);
    // the copy's Send OSC box names the id here, and a target it doesn't move stays as it is.
    let flow = SavedFlow {
        boxes: vec![
            parse_element(
                r#"<action id="b1" type="send-osc"><property type="string"><name>target</name><value>a1b2c3</value></property><property type="string"><name>target-name</name><value>Mixer</value></property></action>"#,
            )
            .unwrap(),
            parse_element(
                r#"<action id="b2" type="send-osc"><property type="string"><name>target</name><value>other</value></property></action>"#,
            )
            .unwrap(),
        ],
        open_ends: Vec::new(),
        ..golden()
    };
    let moves = BTreeMap::from([("a1b2c3".to_owned(), "here-7".to_owned())]);
    let (mut source, _) = uuids();
    let copied = copy_flow(&flow, &mut source, &InsertChoices::default(), &moves, None);
    assert_eq!(
        setting(&copied.boxes[0], "target").as_deref(),
        Some("here-7")
    );
    assert_eq!(
        setting(&copied.boxes[0], "target-name").as_deref(),
        Some("Mixer")
    );
    assert_eq!(
        setting(&copied.boxes[1], "target").as_deref(),
        Some("other")
    );
    // With no moves the target is the flow's own.
    let (copied, _) = copy(&flow, &InsertChoices::default());
    assert_eq!(
        setting(&copied.boxes[0], "target").as_deref(),
        Some("a1b2c3")
    );
}

/// Open end 1's stick in the flow file (the user's Q3 a) and two others.
const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";
const OTHER: &str = "22222222-2222-4222-8222-2222222222ee";
const DROP: &str = "33333333-3333-4333-8333-333333333333";

/// A Condition box `id` that tests Button 3 of `stick`.
fn tests_stick(id: &str, stick: &str) -> Element {
    parse_element(&format!(
        r#"<action id="{id}" type="condition"><condition><property type="string"><name>condition-type</name><value>joystick</value></property><input><property type="uuid"><name>device-guid</name><value>{stick}</value></property><property type="input_type"><name>input-type</name><value>button</value></property><property type="int"><name>input-id</name><value>3</value></property></input></condition></action>"#
    ))
    .unwrap()
}

/// The stick a copied Condition box tests.
fn tested_stick(b: &Element) -> String {
    let input = b.child("condition").and_then(|c| c.child("input")).unwrap();
    setting(input, "device-guid").unwrap()
}

/// A flow whose open end 1 is on `stick`, with one box testing OWN and one testing OTHER.
fn stick_flow(stick: Option<&str>) -> SavedFlow {
    SavedFlow {
        boxes: vec![tests_stick("b1", OWN), tests_stick("b2", OTHER)],
        open_ends: vec![crate::action_library::OpenEnd {
            n: 1,
            to: "b1".to_owned(),
        }],
        stick: stick.map(str::to_owned),
        ..golden()
    }
}

fn copy_onto(flow: &SavedFlow, drop_stick: Option<&str>) -> CopiedFlow {
    let (mut source, _) = uuids();
    copy_flow(
        flow,
        &mut source,
        &InsertChoices::default(),
        &BTreeMap::new(),
        drop_stick,
    )
}

#[test]
fn a_box_testing_open_end_1s_stick_tests_the_stick_it_is_dropped_on() {
    // The user's Q3 a (08 S120's rule): dropped on a control of DROP, the box that tested open
    // end 1's stick tests DROP.
    let copied = copy_onto(&stick_flow(Some(OWN)), Some(DROP));
    assert_eq!(tested_stick(&copied.boxes[0]), DROP);
    // Spelled as the flow names it (upper case, braces): the same stick.
    let loud = format!("{{{}}}", OWN.to_uppercase());
    let copied = copy_onto(&stick_flow(Some(&loud)), Some(DROP));
    assert_eq!(tested_stick(&copied.boxes[0]), DROP);
}

#[test]
fn a_box_testing_another_stick_keeps_its_id() {
    let copied = copy_onto(&stick_flow(Some(OWN)), Some(DROP));
    assert_eq!(tested_stick(&copied.boxes[1]), OTHER);
}

#[test]
fn a_flow_with_no_stick_or_a_drop_on_no_control_changes_no_stick() {
    let copied = copy_onto(&stick_flow(None), Some(DROP));
    assert_eq!(tested_stick(&copied.boxes[0]), OWN);
    assert_eq!(tested_stick(&copied.boxes[1]), OTHER);
    // Dropped on empty chart or a lane: no control, so no stick to test instead.
    let copied = copy_onto(&stick_flow(Some(OWN)), None);
    assert_eq!(tested_stick(&copied.boxes[0]), OWN);
    // Dropped on a control of open end 1's own stick: nothing to change.
    let copied = copy_onto(&stick_flow(Some(OWN)), Some(OWN));
    assert_eq!(tested_stick(&copied.boxes[0]), OWN);
}
