// SPDX-License-Identifier: GPL-3.0-only

//! The cut (16 S177, S179-S181). Each test builds its profile from text, as the editor's test
//! profile is shaped (`ui/flow_editor_window/tests.rs`: Button 1 start `s1` -> Tempo `t1`,
//! short -> `k1`, long -> `k2`). Before `action_library::cut` existed every one of them failed
//! to build.

use std::collections::HashMap;

use super::*;
use crate::action_library::{read_gflow, write_gflow, FileUse};
use crate::file_refs::Places;
use crate::flow::{connections_of, place_of, FlowGraph};
use crate::profile_xml::{read, write};

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

/// One input with its binding starts `(id, [boxes it connects to])`.
fn input(mode: &str, id: u32, starts: &[(&str, &[&str])]) -> String {
    let starts: String = starts
        .iter()
        .map(|(start, to)| {
            let connects: String = to
                .iter()
                .enumerate()
                .map(|(i, to)| format!(r#"<connect id="{start}c{}" to="{to}"/>"#, i + 1))
                .collect();
            format!(r#"<binding id="{start}"><behavior>button</behavior>{connects}</binding>"#)
        })
        .collect();
    format!(
        r#"<input><device-id>{DEVICE}</device-id><input-type>button</input-type><mode>{mode}</mode><input-id>{id}</input-id>{starts}</input>"#
    )
}

/// A profile from its inputs' and library's text.
fn profile(inputs: &str, library: &str) -> Profile {
    profile_naming(inputs, library, "")
}

/// The same, with `devices` (`<device>` elements) after the stick's in the device list.
fn profile_naming(inputs: &str, library: &str, devices: &str) -> Profile {
    read(&format!(
        r#"<?xml version="1.0" ?>
<profile version="17">
<inputs>{inputs}</inputs>
<settings><startup-mode>Last Active</startup-mode></settings>
<library>{library}</library>
<modes><mode>Default</mode><mode parent="Default">Combat</mode></modes>
<scripts/>
<devices><device><device-id>{DEVICE}</device-id><device-name>Stick</device-name></device>{devices}</devices>
</profile>"#
    ))
    .unwrap()
}

/// A Tempo box; `extra` follows its settings (a place, connections, a lane).
fn tempo(id: &str, extra: &str) -> String {
    format!(
        r#"<action id="{id}" type="tempo"><property type="float"><name>threshold</name><value>0.75</value></property><property type="string"><name>activate-on</name><value>press</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property>{extra}</action>"#
    )
}

/// A Key A box.
fn key_a(id: &str, extra: &str) -> String {
    format!(
        r#"<action id="{id}" type="map-to-keyboard"><input><property type="int"><name>scan-code</name><value>30</value></property><property type="bool"><name>is-extended</name><value>False</value></property></input><property type="string"><name>action-label</name><value>Key A</value></property><property type="activation-mode"><name>activation-mode</name><value>press</value></property>{extra}</action>"#
    )
}

fn send_osc(id: &str, target: &str, extra: &str) -> String {
    format!(
        r#"<action id="{id}" type="send-osc"><property type="string"><name>target</name><value>{target}</value></property><property type="string"><name>address</name><value>/gear</value></property>{extra}</action>"#
    )
}

fn connect(id: &str, point: &str, to: &str) -> String {
    format!(r#"<connect id="{id}" point="{point}" to="{to}"/>"#)
}

/// Button 1 start `s1` -> Tempo `t1`, short -> `k1`, long -> `k2` (the editor's test profile).
fn short_long() -> Profile {
    profile(
        &input("Default", 1, &[("s1", &["t1"])]),
        &format!(
            "{}{}{}",
            tempo(
                "t1",
                &format!(
                    "{}{}",
                    connect("c3", "short", "k1"),
                    connect("c4", "long", "k2")
                )
            ),
            key_a("k1", ""),
            key_a("k2", "")
        ),
    )
}

fn ids(ids: &[&str]) -> Vec<BoxId> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn cut_of(
    profile: &Profile,
    selected: &[&str],
    drawn: &[(&str, i32, i32)],
    osc: &[FlowOscTarget],
) -> Result<Cut, NoBoxes> {
    let drawn: HashMap<BoxId, Place> = drawn
        .iter()
        .map(|(id, x, y)| ((*id).to_owned(), Place { x: *x, y: *y }))
        .collect();
    cut(&CutInput {
        profile,
        graph: &FlowGraph::of(profile),
        selected: &ids(selected),
        drawn: &drawn,
        osc_targets: osc,
        osc_inputs: &[],
    })
}

fn row(id: &str, name: &str) -> FlowOscTarget {
    FlowOscTarget {
        id: id.to_owned(),
        name: name.to_owned(),
        host: "192.168.1.9".to_owned(),
        port: 9000,
    }
}

fn box_ids(cut: &Cut) -> Vec<&str> {
    cut.flow
        .boxes
        .iter()
        .map(|b| b.attribute("id").unwrap())
        .collect()
}

#[test]
fn the_flow_holds_the_selected_boxes_and_the_connections_between_them() {
    let p = short_long();
    let cut = cut_of(&p, &["t1", "k1", "k2"], &[], &[]).unwrap();
    assert_eq!(box_ids(&cut), ["t1", "k1", "k2"]);
    for (kept, original) in cut.flow.boxes.iter().zip(&p.library) {
        assert_eq!(settings_of(kept), settings_of(original));
    }
    let connections = cut.flow.connections();
    assert_eq!(connections.len(), 2);
    assert_eq!(
        (connections[0].id.as_str(), connections[0].point.as_str()),
        ("c3", "short")
    );
    assert_eq!(
        (connections[0].to.as_str(), connections[0].order),
        ("k1", 1)
    );
    assert_eq!(
        (connections[1].id.as_str(), connections[1].point.as_str()),
        ("c4", "long")
    );
    assert_eq!(
        (connections[1].to.as_str(), connections[1].order),
        ("k2", 1)
    );
    assert_eq!(cut.dropped, 0);
    assert_eq!(cut.flow.name, "");
    assert_eq!(cut.flow.description, "");
    assert_eq!(cut.flow.level, FlowLevel::Advanced);
    assert!(cut.flow.texts.is_none());
    // The example of the contract: one open end into the Tempo, from the start.
    assert_eq!(
        cut.flow.open_ends,
        [OpenEnd {
            n: 1,
            to: "t1".to_owned()
        }]
    );
}

#[test]
fn each_connection_from_outside_is_one_open_end() {
    // s1 and s2 both lead into t1; the unselected Tempo t9's `short` leads into k1.
    let p = profile(
        &format!(
            "{}{}",
            input("Default", 1, &[("s1", &["t1"])]),
            input("Default", 2, &[("s2", &["t1"])])
        ),
        &format!(
            "{}{}{}{}",
            tempo("t1", &connect("c3", "short", "k1")),
            key_a("k1", ""),
            tempo("t9", &connect("c9", "short", "k1")),
            key_a("k9", "")
        ),
    );
    let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
    assert_eq!(cut.ends.len(), 3);
    let into = |to: &str| cut.ends.iter().filter(|e| e.to == to).count();
    assert_eq!((into("t1"), into("k1")), (2, 1));
    assert!(cut
        .ends
        .iter()
        .any(|e| e.to == "t1" && e.from == Outside::Start("s1".to_owned())));
    assert!(cut
        .ends
        .iter()
        .any(|e| e.to == "t1" && e.from == Outside::Start("s2".to_owned())));
    assert!(cut.ends.iter().any(|e| e.to == "k1"
        && e.from
            == Outside::Box {
                id: "t9".to_owned(),
                point: "short".to_owned()
            }));
    // The same numbers in the flow and in the ends, 1..=3.
    let numbers: Vec<u32> = cut.flow.open_ends.iter().map(|e| e.n).collect();
    assert_eq!(numbers, [1, 2, 3]);
    for (end, kept) in cut.ends.iter().zip(&cut.flow.open_ends) {
        assert_eq!((end.n, &end.to), (kept.n, &kept.to));
    }
}

#[test]
fn open_ends_are_numbered_left_to_right_then_top_down_by_drawn_place() {
    // Four starts in two bindings' bands (Default, Combat). sE is first in the file and
    // leads into ta but isn't drawn; sC and sD both lead into tc.
    let p = profile(
        &format!(
            "{}{}{}",
            input("Default", 1, &[("sE", &["ta"]), ("sA", &["ta"])]),
            input("Combat", 2, &[("sB", &["tb"])]),
            input("Default", 3, &[("sC", &["tc"]), ("sD", &["tc"])])
        ),
        &format!("{}{}{}", tempo("ta", ""), tempo("tb", ""), tempo("tc", "")),
    );
    let drawn = [
        ("ta", 300, 40),
        ("tb", 100, 260),
        ("tc", 100, 500),
        ("sA", 0, 40),
        ("sB", 0, 260),
        ("sC", 0, 400),
        ("sD", 0, 100),
    ];
    let cut = cut_of(&p, &["ta", "tb", "tc"], &drawn, &[]).unwrap();
    let order: Vec<(u32, &str, &Outside)> = cut
        .ends
        .iter()
        .map(|e| (e.n, e.to.as_str(), &e.from))
        .collect();
    let start = |id: &str| Outside::Start(id.to_owned());
    assert_eq!(
        order,
        [
            (1, "tb", &start("sB")),
            (2, "tc", &start("sD")),
            (3, "tc", &start("sC")),
            (4, "ta", &start("sA")),
            (5, "ta", &start("sE")),
        ]
    );
    let flow_ends: Vec<(u32, &str)> = cut
        .flow
        .open_ends
        .iter()
        .map(|e| (e.n, e.to.as_str()))
        .collect();
    assert_eq!(
        flow_ends,
        [(1, "tb"), (2, "tc"), (3, "tc"), (4, "ta"), (5, "ta")]
    );
}

#[test]
fn a_send_osc_box_brings_its_target_row() {
    let p = profile(
        &input("Default", 1, &[("s1", &["o1", "o2", "o3", "o4"])]),
        &format!(
            "{}{}{}{}",
            send_osc("o1", "a1", ""),
            send_osc("o2", "reply", ""),
            send_osc("o3", "zz", ""),
            send_osc("o4", " a1 ", "")
        ),
    );
    let rows = [
        row("a1", "Mixer"),
        row("a2", "Other"),
        row("reply", "Never"),
    ];
    let cut = cut_of(&p, &["o1"], &[], &rows).unwrap();
    assert_eq!(cut.flow.osc_targets, [rows[0].clone()]);
    // Once each, even when two boxes name it.
    let cut = cut_of(&p, &["o1", "o4"], &[], &rows).unwrap();
    assert_eq!(cut.flow.osc_targets, [rows[0].clone()]);
    // "reply" names none; a target the program lacks gives none.
    assert!(cut_of(&p, &["o2"], &[], &rows)
        .unwrap()
        .flow
        .osc_targets
        .is_empty());
    assert!(cut_of(&p, &["o3"], &[], &rows)
        .unwrap()
        .flow
        .osc_targets
        .is_empty());
    // With no rows at all there is nothing to bring.
    assert!(cut_of(&p, &["o1"], &[], &[])
        .unwrap()
        .flow
        .osc_targets
        .is_empty());
}

#[test]
fn a_connection_to_a_box_not_selected_is_dropped_and_counted() {
    let p = short_long();
    let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
    assert_eq!(cut.dropped, 1);
    let connections = connections_of(&cut.flow.boxes[0]);
    assert_eq!(connections.len(), 1);
    assert_eq!(connections[0].id, "c3");
    assert_eq!(connections[0].point, "short");
    assert_eq!(connections[0].order, 1);
    assert_eq!(connections[0].to, "k1");
}

#[test]
fn control_boxes_are_never_part_of_a_flow() {
    let p = short_long();
    let cut = cut_of(&p, &["s1", "t1"], &[], &[]).unwrap();
    assert_eq!(cut.left_out, ["s1"]);
    assert_eq!(box_ids(&cut), ["t1"]);
    // The control still feeds the flow: it is its open end.
    assert_eq!(cut.ends.len(), 1);
    assert_eq!(cut.ends[0].from, Outside::Start("s1".to_owned()));
}

#[test]
fn only_control_boxes_selected_is_select_boxes_first() {
    let p = short_long();
    for selected in [&["s1"][..], &[][..]] {
        let Err(error) = cut_of(&p, selected, &[], &[]) else {
            panic!("a cut of {selected:?} must refuse");
        };
        assert_eq!(error, NoBoxes);
        assert_eq!(error.to_string(), "Select boxes first.");
    }
}

#[test]
fn a_moved_box_keeps_its_drawn_place_and_an_unmoved_one_none() {
    // k1 sits in the second band with the saved place (20, 10); its drawn place adds the band's top.
    let p = profile(
        &format!(
            "{}{}",
            input("Default", 1, &[("s1", &["t1"])]),
            input("Combat", 2, &[("s2", &["k1"])])
        ),
        &format!(
            "{}{}{}",
            tempo("t1", &connect("c3", "short", "k1")),
            key_a("k1", r#"<place x="20" y="10"/>"#),
            key_a("k2", "")
        ),
    );
    let drawn = [("t1", 5, 5), ("k1", 20, 410), ("k2", 90, 90)];
    let cut = cut_of(&p, &["t1", "k1", "k2"], &drawn, &[]).unwrap();
    let place = |id: &str| {
        cut.flow
            .boxes
            .iter()
            .find(|b| b.attribute("id") == Some(id))
            .and_then(place_of)
    };
    assert_eq!(place("k1"), Some(Place { x: 20, y: 410 }));
    assert_eq!(place("t1"), None);
    assert_eq!(place("k2"), None);
}

#[test]
fn no_lane_and_no_non_setting_child_is_copied() {
    let p = profile(
        "",
        &format!(
            "{}{}",
            tempo(
                "t1",
                &format!(
                    r#"<place x="1" y="2"/>{}<lane mode="Combat"/>"#,
                    connect("c3", "short", "k1")
                )
            ),
            key_a("k1", "")
        ),
    );
    let cut = cut_of(&p, &["t1", "k1"], &[("t1", 7, 8)], &[]).unwrap();
    let kept = &cut.flow.boxes[0];
    assert!(kept.child("lane").is_none());
    assert_eq!(settings_of(kept), settings_of(&p.library[0]));
    assert_eq!(place_of(kept), Some(Place { x: 7, y: 8 }));
    assert_eq!(connections_of(kept).len(), 1);
}

#[test]
fn the_cut_leaves_the_profile_as_it_was() {
    let p = short_long();
    let before = write(&p);
    let graph = FlowGraph::of(&p);
    let selected = ids(&["s1", "t1", "k1"]);
    let drawn = HashMap::new();
    let cut = cut(&CutInput {
        profile: &p,
        graph: &graph,
        selected: &selected,
        drawn: &drawn,
        osc_targets: &[],
        osc_inputs: &[],
    })
    .unwrap();
    assert_eq!(cut.dropped, 1);
    assert_eq!(write(&p), before);
    assert_eq!(p, read(&before).unwrap());
}

#[test]
fn a_cut_saved_and_read_back_is_the_same_flow() {
    let p = profile(
        &input("Default", 1, &[("s1", &["t1"])]),
        &format!(
            "{}{}{}",
            tempo(
                "t1",
                &format!(
                    "{}{}",
                    connect("c3", "short", "k1"),
                    connect("c4", "long", "o1")
                )
            ),
            key_a("k1", r#"<place x="300" y="100"/>"#),
            send_osc("o1", "a1", "")
        ),
    );
    let rows = [row("a1", "Mixer")];
    let drawn = [("t1", 100, 150), ("k1", 300, 130), ("o1", 300, 250)];
    let mut cut = cut_of(&p, &["t1", "k1", "o1"], &drawn, &rows).unwrap();
    cut.flow.name = "Short and long".to_owned();
    let places = Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles");
    let kept = cut.flow.normalized(&places);
    assert_eq!(kept.check(), Ok(()));
    let text = write_gflow(&kept, FileUse::Export, "2.0.7");
    let (back, _) = read_gflow(&text).unwrap();
    assert_eq!(back.boxes, kept.boxes);
    assert_eq!(back.connections(), kept.connections());
    assert_eq!(back.connections().len(), 2);
    assert_eq!(back.open_ends, kept.open_ends);
    assert_eq!(
        back.open_ends,
        [OpenEnd {
            n: 1,
            to: "b1".to_owned()
        }]
    );
    // An exported file keeps each OSC target's address and port (the user's Q4 a); the row comes back whole.
    assert_eq!(back.osc_targets.len(), 1);
    assert_eq!(back.osc_targets[0].id, "a1");
    assert_eq!(back.osc_targets[0].name, "Mixer");
    assert_eq!(back.osc_targets[0].port, 9000);
    assert_eq!(back.osc_targets[0].host, "192.168.1.9");
    assert_eq!(back.name, "Short and long");
}

/// An input on `device` with one start `(id, box it connects to)`.
fn input_on(device: &str, id: u32, start: &str, to: &str) -> String {
    format!(
        r#"<input><device-id>{device}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{id}</input-id><binding id="{start}"><behavior>button</behavior><connect id="{start}c1" to="{to}"/></binding></input>"#
    )
}

/// The user's Q3 a: the cut fills `SavedFlow.stick` with open end 1's source binding's device,
/// in the one form (lower case with dashes). Fails on the old cut, which left it None.
#[test]
fn open_end_ones_stick_is_its_source_bindings_device_lower_dashed() {
    // The device is written upper case in braces, as an older file may hold it.
    let p = profile(
        &input_on("{AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE}", 1, "s1", "t1"),
        &format!(
            "{}{}",
            tempo("t1", &connect("c3", "short", "k1")),
            key_a("k1", "")
        ),
    );
    let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
    assert_eq!(cut.flow.open_ends.len(), 1);
    assert_eq!(
        cut.flow.stick.as_deref(),
        Some("aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee")
    );
}

/// The same device as the profile's ordinary test stick (`DEVICE`) comes back unchanged.
#[test]
fn a_stick_that_is_already_lower_dashed_stays_so() {
    let cut = cut_of(&short_long(), &["t1", "k1", "k2"], &[], &[]).unwrap();
    assert_eq!(cut.flow.stick.as_deref(), Some(DEVICE));
}

/// A lane start, a Logical Device, OSC or the Keyboard are no stick: None.
#[test]
fn a_cut_whose_open_end_one_has_no_stick_has_none() {
    let lib = format!(
        "{}{}",
        tempo("t1", &connect("c3", "short", "k1")),
        key_a("k1", "")
    );
    for device in [
        crate::device_class::UUID_LOGICAL_DEVICE,
        crate::device_class::UUID_OSC,
        crate::device_class::UUID_KEYBOARD,
    ] {
        let p = profile(&input_on(device, 1, "s1", "t1"), &lib);
        let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
        assert_eq!(cut.flow.open_ends.len(), 1, "{device}");
        assert_eq!(cut.flow.stick, None, "{device}");
    }
    // Nothing leads in: no open end, no stick.
    let p = profile("", &lib);
    let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
    assert!(cut.flow.open_ends.is_empty());
    assert_eq!(cut.flow.stick, None);
}

/// Only open end 1 decides: two ends into one box, the upper source (end 1) on the Logical
/// Device and the lower one on a stick give None; drawn the other way round, the stick.
#[test]
fn only_open_end_one_decides_the_stick() {
    let p = profile(
        &format!(
            "{}{}",
            input_on(crate::device_class::UUID_LOGICAL_DEVICE, 1, "s1", "t1"),
            input_on(DEVICE, 2, "s2", "t1")
        ),
        &format!(
            "{}{}",
            tempo("t1", &connect("c3", "short", "k1")),
            key_a("k1", "")
        ),
    );
    let cut = cut_of(&p, &["t1", "k1"], &[("s1", 0, 0), ("s2", 0, 100)], &[]).unwrap();
    assert_eq!(cut.ends[0].from, Outside::Start("s1".to_owned()));
    assert_eq!(cut.flow.stick, None);
    let cut = cut_of(&p, &["t1", "k1"], &[("s1", 0, 100), ("s2", 0, 0)], &[]).unwrap();
    assert_eq!(cut.ends[0].from, Outside::Start("s2".to_owned()));
    assert_eq!(cut.flow.stick.as_deref(), Some(DEVICE));
}

const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const VJOY: &str = "33333333-3333-4333-8333-333333333333";

/// The device list entry naming `VJOY` as a vJoy (a vJoy used as an input has no fixed id).
fn vjoy_named() -> String {
    format!("<device><device-id>{VJOY}</device-id><device-name>vJoy Device</device-name></device>")
}

/// Review s2 finding 1, the lead: one "is a stick" rule (`flow::is_stick`); a vJoy is no stick.
/// Fails on the old cut, which knew only the fixed ids.
#[test]
fn a_vjoy_control_is_no_stick() {
    let p = profile_naming(
        &input_on(VJOY, 1, "s1", "t1"),
        &format!(
            "{}{}",
            tempo("t1", &connect("c3", "short", "k1")),
            key_a("k1", "")
        ),
        &vjoy_named(),
    );
    let cut = cut_of(&p, &["t1", "k1"], &[], &[]).unwrap();
    assert_eq!(cut.ends[0].from, Outside::Start("s1".to_owned()));
    assert_eq!(cut.flow.stick, None);
}

/// Review s2 finding 2, the lead: "Follow open end 1 back through the unselected box to the
/// binding that reaches it, and use its stick if exactly one stick reaches it; else None."
/// Fails on the old cut, which gave None for every box source.
#[test]
fn open_end_one_from_an_unselected_box_takes_the_one_stick_that_reaches_it() {
    let lib = |extra: &str| {
        format!(
            "{}{}{}",
            tempo("t8", &connect("c8", "short", "t9")),
            tempo("t9", &connect("c9", "short", "k1")),
            key_a("k1", extra)
        )
    };
    let stick_of = |inputs: String, devices: &str| {
        let p = profile_naming(&inputs, &lib(""), devices);
        let cut = cut_of(&p, &["k1"], &[], &[]).unwrap();
        assert_eq!(
            cut.ends[0].from,
            Outside::Box {
                id: "t9".to_owned(),
                point: "short".to_owned()
            }
        );
        cut.flow.stick
    };
    let one = Some(DEVICE.to_owned());
    // One stick, straight into the box or through another unselected box.
    assert_eq!(stick_of(input_on(DEVICE, 1, "s1", "t9"), ""), one);
    assert_eq!(stick_of(input_on(DEVICE, 1, "s1", "t8"), ""), one);
    // Two bindings of the same stick are one stick.
    let both = input_on(DEVICE, 1, "s1", "t9") + &input_on(DEVICE, 2, "s2", "t8");
    assert_eq!(stick_of(both, ""), one);
    // The Keyboard or a vJoy beside it is no stick, so one stick still reaches it.
    let keys = input_on(DEVICE, 1, "s1", "t9")
        + &input_on(crate::device_class::UUID_KEYBOARD, 2, "s2", "t9");
    assert_eq!(stick_of(keys, ""), one);
    let vjoy = input_on(DEVICE, 1, "s1", "t9") + &input_on(VJOY, 2, "s2", "t8");
    assert_eq!(stick_of(vjoy, &vjoy_named()), one);
    // Two sticks, or none: None.
    let two = input_on(DEVICE, 1, "s1", "t9") + &input_on(OTHER, 2, "s2", "t8");
    assert_eq!(stick_of(two, ""), None);
    assert_eq!(stick_of(input_on(VJOY, 1, "s1", "t9"), &vjoy_named()), None);
    assert_eq!(stick_of(String::new(), ""), None);
}

/// A Condition box testing OSC input `kind` `number`, by its `osc-uid` when `uid` isn't "".
fn osc_test(id: &str, kind: &str, number: i64, uid: &str, extra: &str) -> String {
    let prop = |t: &str, name: &str, value: &str| {
        format!(r#"<property type="{t}"><name>{name}</name><value>{value}</value></property>"#)
    };
    let mut input = prop("string", "device-guid", crate::device_class::UUID_OSC)
        + &prop("string", "input-type", kind)
        + &prop("int", "input-id", &number.to_string());
    if !uid.is_empty() {
        input += &prop("string", "osc-uid", uid);
    }
    format!(
        r#"<action id="{id}" type="condition"><condition>{}<input>{input}</input></condition>{extra}</action>"#,
        prop("string", "condition-type", "joystick")
    )
}

fn osc_input_row(uid: &str, kind: &str, number: i64, address: &str) -> OscInputRow {
    serde_json::json!({"uid": uid, "type": kind, "id": number, "label": address,
        "address": address, "mode": "button"})
    .as_object()
    .unwrap()
    .clone()
}

/// The lead (2026-12-24): "C's cut fills it": the flow keeps the row of each OSC input its kept
/// boxes name, from OSC's rows (by uid, else by type and number), once each; a row only a box
/// left out names stays out. Fails on s2/fix-store's cut, which left the rows empty.
#[test]
fn the_cut_brings_the_row_of_each_osc_input_its_boxes_name() {
    let p = profile(
        &input("Default", 1, &[("s1", &["o1"])]),
        &format!(
            "{}{}{}{}",
            osc_test("o1", "button", 5, "u-fader", ""),
            osc_test("o2", "axis", 2, "", ""),
            osc_test("o3", "button", 5, "u-fader", ""),
            osc_test("o4", "button", 7, "u-left-out", "")
        ),
    );
    let fader = osc_input_row("u-fader", "button", 5, "/fader/1");
    let knob = osc_input_row("u-knob", "axis", 2, "/knob/2");
    let rows = vec![
        osc_input_row("u-left-out", "button", 7, "/left"),
        knob.clone(),
        osc_input_row("u-other", "button", 9, "/other"),
        fader.clone(),
    ];
    let graph = FlowGraph::of(&p);
    let selected = ids(&["o1", "o2", "o3"]);
    let drawn = HashMap::new();
    let cut = cut(&CutInput {
        profile: &p,
        graph: &graph,
        selected: &selected,
        drawn: &drawn,
        osc_targets: &[],
        osc_inputs: &rows,
    })
    .unwrap();
    assert_eq!(cut.flow.osc_inputs, vec![fader.clone(), knob.clone()]);
    // Named and saved, then read back: the rows are the file's.
    let mut flow = cut.flow;
    flow.name = "Faders".to_owned();
    let saved = flow.normalized(&Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents"));
    assert_eq!(saved.osc_inputs, vec![fader, knob]);
    let text = write_gflow(&saved, FileUse::Export, "2.0.7");
    assert_eq!(read_gflow(&text).unwrap().0.osc_inputs, saved.osc_inputs);
}
