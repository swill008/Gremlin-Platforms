// SPDX-License-Identifier: GPL-3.0-only

//! BINDING-FLOW stage 1, the Device Library's compare carries boxes, connections (with their
//! order) and places (16 S97; 10 S79, S82, S85-S87; 08 S147): a configuration saved from a
//! profile with a fork, a join, a Wait loop, a shared box and placed boxes reads back and
//! compares the same as itself with other ids, other places or no places (so a box moved
//! after Save never makes the active configuration read "edited since saved"), and differs
//! when a connection's order, or a box's settings that two controls share, differs. The
//! restore half of the path (apply to a profile, keeping places) is in
//! `device_pack/tests/connections.rs`, which uses the same fixture. `shape` and
//! `check_fixture_shape` keep the fixture honest (an empty shape can't pass for a match).
//! Every test fails on today's code: the configuration holds the old layout's lists, and the
//! compare keeps every attribute of a box, a place included.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(dead_code, reason = "the fixture is shared by the tests of this file")]

use std::collections::HashMap;

use serde_json::json;

use crate::flow::xml::place_of;
use crate::flow::FlowGraph;
use crate::library_contents::{compare, Contents, Diff};
use crate::profile_xml::read;
use crate::stores::PackMembers;
use crate::usages::tests::{fake_from, Fake};

const LABEL: &str = r#"{"format":"gremlin-device","version":3,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;

/// vJoy 1 and 2 with eight buttons, two axes and a hat.
fn facts() -> Fake {
    let vjoy = json!({
        "listed": true,
        "claim": {"buttons": [1, 2, 3, 4, 5, 6, 7, 8], "axes": [1, 2], "hats": [1]},
        "driver": {"buttons": [1, 2, 3, 4, 5, 6, 7, 8], "axes": [1, 2], "hats": [1]},
    });
    let spec = json!({
        "xbox": {"count": 1, "available": true},
        "osc": {"enabled": true, "targets": ["here"], "inputs": []},
        "unplugged": [],
        "device_names": {},
        "vjoy_names": {},
        "vjoy": {"1": vjoy, "2": vjoy},
        "logical": [],
    });
    fake_from(&spec, &json!({}))
}

// ---- the one profile every test here sends through a path --------------------------------
//
// Button 1 has a fork (its start connects to Tempo, then to the shared Map to vJoy) and the
// Tempo's long point has two connections (so their order matters); Tempo's short point goes
// to a Wait box that connects back to the Tempo (a loop through a Wait); the Map to vJoy
// box on Button 1's start is shared with Button 2 (a join); every box is placed.

const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// One copy of the profile: `tag` begins every id (so two copies share none), `shift` moves
/// every place, `places` false leaves them out, `swapped` puts the Tempo's two long
/// connections the other way round, `k_button` is the vJoy button of the shared box.
#[derive(Clone, Copy)]
struct Flow {
    tag: char,
    shift: i32,
    places: bool,
    swapped: bool,
    k_button: u32,
}

const FLOW: Flow = Flow {
    tag: 'a',
    shift: 0,
    places: true,
    swapped: false,
    k_button: 1,
};

fn uid(tag: char, n: u32) -> String {
    format!("{tag}0000000-0000-4000-8000-{n:012}")
}

fn cid(tag: char, n: u32) -> String {
    format!("{tag}1111111-0000-4000-8000-{n:012}")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn at(f: Flow, x: i32, y: i32) -> String {
    if f.places {
        format!("<place x=\"{}\" y=\"{}\"/>", x + f.shift, y + f.shift)
    } else {
        String::new()
    }
}

/// The ids of the boxes of a copy: (start of Button 1, start of Button 2, Tempo, Wait, the
/// shared Map to vJoy, the second Map to vJoy).
fn ids(f: Flow) -> [String; 6] {
    [1, 2, 11, 12, 13, 14].map(|n| uid(f.tag, n))
}

/// The two `<input>` blocks and the four `<action>` blocks of a copy.
fn flow_parts(f: Flow) -> (Vec<String>, Vec<String>) {
    let [s1, s2, t, w, k, k2] = ids(f);
    let c = |n: u32| cid(f.tag, n);
    let (first, second) = if f.swapped { (&k2, &k) } else { (&k, &k2) };
    let input = |number: u32, binding: String| {
        format!(
            "<input><device-id>{OWN}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{number}</input-id>{binding}</input>"
        )
    };
    let inputs = vec![
        input(
            1,
            format!(
                "<binding id=\"{s1}\"><behavior>button</behavior><note>Fire</note>{}\
                 <connect id=\"{}\" to=\"{t}\"/><connect id=\"{}\" to=\"{k}\"/></binding>",
                at(f, 0, 120),
                c(1),
                c(2)
            ),
        ),
        input(
            2,
            format!(
                "<binding id=\"{s2}\"><behavior>button</behavior>\
                 <connect id=\"{}\" to=\"{k}\"/></binding>",
                c(3)
            ),
        ),
    ];
    let vjoy = |id: &str, button: u32, place: String| {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}{place}</action>",
            prop("int", "vjoy-device-id", "1"),
            prop("input_type", "vjoy-input-type", "button"),
            prop("int", "vjoy-input-id", &button.to_string()),
        )
    };
    let actions = vec![
        format!(
            "<action id=\"{t}\" type=\"tempo\">{}<connect id=\"{}\" point=\"short\" to=\"{w}\"/>\
             <connect id=\"{}\" point=\"long\" to=\"{first}\"/>\
             <connect id=\"{}\" point=\"long\" to=\"{second}\"/></action>",
            at(f, 40, 120),
            c(4),
            c(5),
            c(6)
        ),
        format!(
            "<action id=\"{w}\" type=\"wait\">{}{}{}{}<connect id=\"{}\" point=\"out\" to=\"{t}\"/></action>",
            prop("int", "wait-ms", "200"),
            prop("string", "repeat-mode", "hold"),
            prop("int", "repeat-count", "2"),
            at(f, 220, 120),
            c(7)
        ),
        vjoy(&k, f.k_button, at(f, 400, 60)),
        vjoy(&k2, 2, at(f, 400, 180)),
    ];
    (inputs, actions)
}

fn flow_xml(f: Flow) -> String {
    let (inputs, actions) = flow_parts(f);
    format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
         <modes><mode>Default</mode></modes><inputs>{}</inputs><library>{}</library></profile>",
        inputs.concat(),
        actions.concat()
    )
}

/// A version 17 profile with no bindings.
fn empty_v17() -> &'static str {
    "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
     <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
     <modes><mode>Default</mode></modes><inputs/><library/></profile>"
}

/// What a profile's boxes, connections (with their order) and places say, with no id in it:
/// a start is named by its control, a box by its kind and place. Two copies with other ids
/// have the same shape; a lost place, connection or order changes it.
#[derive(Debug, PartialEq, Eq)]
struct Shape {
    boxes: Vec<String>,
    connections: Vec<(String, String, String, u32)>,
}

fn shape(text: &str) -> Shape {
    let profile = read(text).unwrap_or_else(|e| panic!("{e}"));
    let graph = FlowGraph::of(&profile);
    let mut label: HashMap<String, String> = HashMap::new();
    for input in &profile.inputs {
        for binding in &input.bindings {
            let place = binding
                .place
                .map_or_else(String::new, |p| format!("@{},{}", p.x, p.y));
            label.insert(
                binding.id.clone(),
                format!("start {}{place}", input.input_id),
            );
        }
    }
    for element in &profile.library {
        let place =
            place_of(element).map_or_else(|| "@none".to_owned(), |p| format!("@{},{}", p.x, p.y));
        label.insert(
            element.attribute("id").unwrap_or_default().to_owned(),
            format!("{}{place}", element.attribute("type").unwrap_or_default()),
        );
    }
    let mut connections: Vec<(String, String, String, u32)> = label
        .keys()
        .flat_map(|id| graph.outs(id))
        .map(|c| {
            (
                label[&c.from].clone(),
                c.point.clone(),
                label[&c.to].clone(),
                c.order,
            )
        })
        .collect();
    connections.sort();
    let mut boxes: Vec<String> = label.values().cloned().collect();
    boxes.sort();
    Shape { boxes, connections }
}

/// The fixture has what its tests rely on (so an empty shape can't pass for a match).
fn check_fixture_shape(shape: &Shape) {
    assert_eq!(shape.boxes.len(), 6, "{shape:?}");
    assert_eq!(shape.connections.len(), 7, "{shape:?}");
    let has = |from: &str, point: &str, to: &str, order: u32| {
        let want = (from.to_owned(), point.to_owned(), to.to_owned(), order);
        assert!(shape.connections.contains(&want), "{want:?} in {shape:?}");
    };
    has("start 1@0,120", "out", "tempo@40,120", 1);
    has("start 1@0,120", "out", "map-to-vjoy@400,60", 2);
    has("start 2", "out", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "short", "wait@220,120", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,180", 2);
    has("wait@220,120", "out", "tempo@40,120", 1);
}

// ---- the configuration -------------------------------------------------------------------

/// The configuration a Save Configuration writes from a profile with this flow: a device file
/// with the module and `bindings/wires.json` (the starts, then the boxes, as the profile has them).
fn saved(f: Flow) -> Contents {
    let (inputs, actions) = flow_parts(f);
    let lines: Vec<String> = inputs
        .iter()
        .map(|_| "stored sentence".to_owned())
        .collect();
    let wires = json!({
        "modes": [{"name": "Default", "lines": lines, "inputs": inputs}],
        "actions": actions,
        "tree": {"Default": ""},
    });
    let module = json!({
        "kind": "control.hardware",
        "device": "Left stick",
        "claim": {
            "buttons": [1, 2, 3],
            "axes": [],
            "hats": [],
            "friendly": {"button:1": "Trigger", "button:2": "Pinky"},
        },
        "nodes": [],
    });
    let members = vec![
        ("gmap.json".to_owned(), LABEL.as_bytes().to_vec()),
        ("module.json".to_owned(), module.to_string().into_bytes()),
        (
            "bindings/wires.json".to_owned(),
            wires.to_string().into_bytes(),
        ),
    ];
    let bytes = PackMembers { members }.write().unwrap();
    Contents::read(&bytes, &facts()).unwrap_or_else(|e| panic!("{e}"))
}

/// The rows that differ, as (section, control, change).
fn differs(left: Flow, right: Flow) -> (Vec<(String, String, String)>, Diff) {
    let diff = compare(&saved(left), &saved(right));
    let rows = diff
        .sections
        .iter()
        .flat_map(|s| {
            s.rows
                .iter()
                .filter(|r| r.change != "same")
                .map(|r| (s.title.clone(), r.name.clone(), r.change.to_owned()))
        })
        .collect();
    (rows, diff)
}

/// 10 S79, S82, 08 S147: the same configuration with other ids is the same, and the fixture
/// holds what the tests below rely on. Fails on the old code: it can't read the starts and
/// boxes of a version 3 file (the old reader looks for lists), so the read fails or the
/// bindings are empty and the rows are not the two controls.
#[test]
fn a_configuration_with_the_flow_reads_and_is_the_same_with_other_ids() {
    check_fixture_shape(&shape(&flow_xml(FLOW)));
    let (rows, diff) = differs(FLOW, Flow { tag: 'b', ..FLOW });
    assert_eq!(rows, Vec::<(String, String, String)>::new());
    assert_eq!(diff.same, ["Everything is the same."]);
    let bindings = &diff.sections[0];
    assert!(bindings.title.starts_with("Bindings"), "{}", bindings.title);
    assert_eq!(
        bindings.rows.len(),
        2,
        "Button 1 and Button 2: {:?}",
        bindings.rows
    );
}

/// 16 S97, 08 S147, 10 S82: a box moved on the canvas after Save is no difference ("Edited
/// since saved" stays off), and neither is a configuration with no places at all. Fails on the
/// old code: the same-configuration text keeps every attribute of a box, a place included.
#[test]
fn a_moved_box_is_the_same_configuration() {
    let (rows, diff) = differs(FLOW, Flow { shift: 25, ..FLOW });
    assert_eq!(rows, Vec::<(String, String, String)>::new(), "{diff:?}");
    let (rows, diff) = differs(
        FLOW,
        Flow {
            places: false,
            ..FLOW
        },
    );
    assert_eq!(rows, Vec::<(String, String, String)>::new(), "{diff:?}");
    assert_eq!(diff.same, ["Everything is the same."]);
}

/// 08 S147, 16 S19: the order of the connections that leave one point is how the binding runs,
/// so the Tempo's long point with its two connections the other way round differs, for the one
/// control that reaches the Tempo and not for the other. Fails on the old code: no connections.
#[test]
fn another_order_of_connections_on_one_point_is_a_difference() {
    let (rows, diff) = differs(
        FLOW,
        Flow {
            swapped: true,
            ..FLOW
        },
    );
    assert_eq!(rows.len(), 1, "{rows:?} in {diff:?}");
    assert!(rows[0].1.starts_with("Button 1"), "{rows:?}");
    assert_eq!(rows[0].2, "changed");
}

/// 08 S142 (read for the Library): a setting of the box two controls share is a change for both
/// of them. Fails on the old code: no shared boxes.
#[test]
fn a_changed_shared_box_is_a_difference_for_every_control_that_reaches_it() {
    let (rows, diff) = differs(
        FLOW,
        Flow {
            k_button: 3,
            ..FLOW
        },
    );
    let names: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    assert_eq!(names.len(), 2, "{rows:?} in {diff:?}");
    assert!(
        names[0].starts_with("Button 1") && names[1].starts_with("Button 2"),
        "{names:?}"
    );
}
